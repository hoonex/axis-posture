// 100% Browser-Local Webcam & MediaPipe Tasks Vision PoseLandmarker Engine
// Zero video leaves the browser; MediaPipe WASM loads on-demand only when starting live measurement.

const MEDIAPIPE_CDN = 'https://cdn.jsdelivr.net/npm/@mediapipe/tasks-vision@0.10.14';
const POSE_MODEL_URL =
  'https://storage.googleapis.com/mediapipe-models/pose_landmarker/pose_landmarker_lite/float16/1/pose_landmarker_lite.task';

export class WebCameraEngine {
  constructor() {
    this.stream = null;
    this.landmarker = null;
    this.loading = false;
    this.running = false;
    this.paused = false;
    this.rafId = 0;
    this.lastInfer = 0;
    this.video = null;
    this.onSample = null;
    this.onError = null;
  }

  async listDevices() {
    if (!navigator.mediaDevices?.enumerateDevices) return [];
    const devs = await navigator.mediaDevices.enumerateDevices();
    return devs
      .filter((d) => d.kind === 'videoinput')
      .map((d, idx) => ({ id: d.deviceId, label: d.label || `카메라 ${idx + 1}` }));
  }

  async _ensureLandmarker() {
    if (this.landmarker) return this.landmarker;
    this.loading = true;
    const vision = await import(/* webpackIgnore: true */ `${MEDIAPIPE_CDN}/vision_bundle.mjs`);
    const fileset = await vision.FilesetResolver.forVisionTasks(`${MEDIAPIPE_CDN}/wasm`);
    this.landmarker = await vision.PoseLandmarker.createFromOptions(fileset, {
      baseOptions: { modelAssetPath: POSE_MODEL_URL, delegate: 'GPU' },
      runningMode: 'VIDEO',
      numPoses: 1,
      minPoseDetectionConfidence: 0.55,
      minPosePresenceConfidence: 0.55,
      minTrackingConfidence: 0.55,
    });
    this.loading = false;
    return this.landmarker;
  }

  async start(videoEl, deviceId, getIntervalMs, onSample, onError) {
    this.stop();
    this.video = videoEl;
    this.onSample = onSample;
    this.onError = onError;
    this.getIntervalMs = getIntervalMs;

    try {
      const constraints = {
        video: deviceId
          ? { deviceId: { exact: deviceId }, width: { ideal: 640 }, height: { ideal: 480 } }
          : { width: { ideal: 640 }, height: { ideal: 480 }, facingMode: 'user' },
        audio: false,
      };
      this.stream = await navigator.mediaDevices.getUserMedia(constraints);
      videoEl.srcObject = this.stream;
      await videoEl.play();
      await this._ensureLandmarker();
      this.running = true;
      this.paused = false;
      this.lastInfer = 0;
      const loop = (ts) => {
        if (!this.running) return;
        this.rafId = requestAnimationFrame(loop);
        if (this.paused || !this.video || this.video.readyState < 2) return;
        const interval = this.getIntervalMs ? this.getIntervalMs() : 100;
        if (ts - this.lastInfer < interval) return;
        this.lastInfer = ts;
        try {
          const res = this.landmarker.detectForVideo(this.video, ts);
          const sample = this._extractSample(res, ts);
          if (this.onSample) this.onSample(sample);
        } catch (err) {
          // Ignore transient single-frame decode issues
        }
      };
      this.rafId = requestAnimationFrame(loop);
    } catch (err) {
      this.stop();
      const msg =
        err?.name === 'NotAllowedError'
          ? '브라우저 카메라 권한이 거부되었습니다. 주소창의 카메라 권한을 허용해 주세요.'
          : err?.name === 'NotFoundError'
            ? '연결된 웹캠을 찾을 수 없습니다.'
            : `카메라 시작 실패: ${err?.message || err}`;
      if (this.onError) this.onError(msg);
      throw err;
    }
  }

  _extractSample(res, ts) {
    const lm = res?.landmarks?.[0];
    const world = res?.worldLandmarks?.[0];
    if (!lm || !world) return { t: ts, visible: [false, false, false, false, false, false], uv: {} };

    // MediaPipe indices: 7=leftEar, 8=rightEar, 11=leftShoulder, 12=rightShoulder, 23=leftHip, 24=rightHip, 0=nose
    const vis = [7, 8, 11, 12, 23, 24].map((i) => (lm[i]?.visibility ?? 0) >= 0.55);
    const uv = {};
    const names = ['ear_l', 'ear_r', 'shoulder_l', 'shoulder_r', 'hip_l', 'hip_r'];
    [7, 8, 11, 12, 23, 24].forEach((idx, k) => {
      if (vis[k]) uv[names[k]] = [lm[idx].x, lm[idx].y];
    });

    const p = (i) => [world[i].x, -world[i].y, -world[i].z]; // Convert MediaPipe Y-down/Z-cam to Axis Y-up/Z-forward
    let neck = null, trunk = null, shoulders = [1, 0, 0], eyes = [1, 0, 0], pitch = 0;

    if (vis[2] && vis[3]) {
      const sL = p(11), sR = p(12);
      const sMid = [(sL[0] + sR[0]) * 0.5, (sL[1] + sR[1]) * 0.5, (sL[2] + sR[2]) * 0.5];
      const sVec = [sL[0] - sR[0], sL[1] - sR[1], sL[2] - sR[2]];
      const sLen = Math.hypot(...sVec) || 1;
      shoulders = [sVec[0] / sLen, sVec[1] / sLen, sVec[2] / sLen];

      if (vis[0] && vis[1]) {
        const eL = p(7), eR = p(8);
        const eMid = [(eL[0] + eR[0]) * 0.5, (eL[1] + eR[1]) * 0.5, (eL[2] + eR[2]) * 0.5];
        const rawNeck = [eMid[0] - sMid[0], eMid[1] - sMid[1], eMid[2] - sMid[2]];
        const nLen = Math.hypot(...rawNeck) || 0.2;
        const scale = 0.2 / nLen;
        neck = [rawNeck[0] * scale, Math.max(0.05, rawNeck[1] * scale), rawNeck[2] * scale];

        const eVec = [eL[0] - eR[0], eL[1] - eR[1], eL[2] - eR[2]];
        const eLen = Math.hypot(...eVec) || 1;
        eyes = [eVec[0] / eLen, eVec[1] / eLen, eVec[2] / eLen];
        if ((lm[0]?.visibility ?? 0) >= 0.55) {
          const nose = p(0);
          const dy = nose[1] - eMid[1];
          const dz = Math.max(0.03, Math.hypot(nose[0] - eMid[0], nose[2] - eMid[2]));
          pitch = Math.max(-40, Math.min(40, (Math.atan2(dy, dz) * 180) / Math.PI));
        }
      }

      if (vis[4] && vis[5]) {
        const hL = p(23), hR = p(24);
        const hMid = [(hL[0] + hR[0]) * 0.5, (hL[1] + hR[1]) * 0.5, (hL[2] + hR[2]) * 0.5];
        const rawTrunk = [sMid[0] - hMid[0], sMid[1] - hMid[1], sMid[2] - hMid[2]];
        const tLen = Math.hypot(...rawTrunk) || 0.5;
        const scale = 0.5 / tLen;
        trunk = [rawTrunk[0] * scale, Math.max(0.12, rawTrunk[1] * scale), rawTrunk[2] * scale];
      }
    }

    return { t: ts, visible: vis, uv, neck, trunk, shoulders, eyes, pitch };
  }

  pause(val) {
    this.paused = val;
  }

  stop() {
    this.running = false;
    cancelAnimationFrame(this.rafId);
    if (this.stream) {
      this.stream.getTracks().forEach((tr) => tr.stop());
      this.stream = null;
    }
    if (this.video) this.video.srcObject = null;
  }
}
