import {
  AxisStage3D,
  blendPose,
  loadAxisMesh,
  poseFromSample,
  uprightPose,
} from './mannequin.js';
import { WebCameraEngine } from './camera.js';

const AXIS_NAMES = [
  '머리 전방', '고개 숙임', '몸통 전방', '어깨 높이 차이',
  '머리 좌우 쏠림', '몸통 좌우 쏠림', '머리 옆 기울임',
];
const DEFAULT_LIMITS = [6.0, 7.5, 6.0, 4.0, 5.0, 5.0, 6.0];
const EXAMPLE_LABELS = [
  '수직 기준', '머리만 앞쪽', '몸통과 함께', '오른쪽 앞',
  '왼쪽 뒤', '골반 가림', '귀 가림', '인식 중단', '복귀',
];
const CORNER_LABELS = ['오른쪽 아래', '왼쪽 아래', '오른쪽 위', '왼쪽 위'];
const CORNER_CLASSES = ['corner-br', 'corner-bl', 'corner-tr', 'corner-tl'];

const STORE_KEY_SETTINGS = 'axis_web_settings_v3';
const STORE_KEY_SESSIONS = 'axis_web_sessions_v3';

function loadSettings() {
  const def = {
    dark: false,
    corner: 2,
    nudgeMode: 0, // 0=3D, 1=simple, 2=off
    speedStop: 1, // 0=절전, 1=스마트 자동, 2=균형, 3=부드럽게
    sensStop: 1,  // 0=여유, 1=보통, 2=꼼꼼
    showOutline: true,
    mirror: false,
    saveSessions: true,
    bgNotify: false,
    limits: [...DEFAULT_LIMITS],
    enabled: [true, true, true, true, true, true, true],
  };
  try {
    return { ...def, ...JSON.parse(localStorage.getItem(STORE_KEY_SETTINGS) || '{}') };
  } catch {
    return def;
  }
}

function makeSampleSessions() {
  const now = Math.floor(Date.now() / 1000);
  const day = 86400;
  const specs = [
    [1, 18, 35, 0.24, 5, 4],
    [2, 11, 42, 0.19, 4, 3],
    [3, 6, 38, 0.22, 4, 3],
    [4, 5, 50, 0.16, 3, 3],
    [5, 3, 44, 0.14, 3, 3],
    [6, 2, 32, 0.11, 2, 2],
    [7, 1, 48, 0.09, 2, 2],
    [8, 0, 36, 0.08, 1, 1],
  ];
  return specs.map(([id, daysAgo, mins, pct, shown, rec]) => {
    const obs = mins * 60000;
    const on = Math.round(obs * pct);
    return {
      id,
      startedUnix: now - daysAgo * day - 3600,
      observedMs: obs,
      validMs: [obs, obs, obs, obs, obs, obs, obs],
      overMs: [on, on * 0.65, on * 0.35, on * 0.18, on * 0.3, on * 0.14, on * 0.22].map(Math.round),
      peakDeg: [12 + pct * 38, 10 + pct * 24, 8.5, 4.7, 7.6, 5.1, 6.9],
      nudgesShown: shown,
      nudgesRecovered: rec,
      mode: '정면·사선 3D',
    };
  });
}

function loadSessions() {
  try {
    const raw = localStorage.getItem(STORE_KEY_SESSIONS);
    if (raw) return JSON.parse(raw);
  } catch {}
  return makeSampleSessions();
}

function sessionScore(s) {
  let maxR = 0;
  for (let i = 0; i < 7; i++) {
    if (s.validMs[i] > 0) maxR = Math.max(maxR, s.overMs[i] / s.validMs[i]);
  }
  return Math.round(Math.max(0.25, Math.min(1, 1 - maxR * 1.15)) * 100);
}

function scoreLevel(score) {
  if (score === null) return { key: 'unknown', label: '대기', color: 'var(--dim)', cls: 'lvl-unknown' };
  if (score >= 85) return { key: 'good', label: '좋음', color: 'var(--teal)', cls: 'lvl-good' };
  if (score >= 65) return { key: 'caution', label: '주의', color: 'var(--amber)', cls: 'lvl-caution' };
  return { key: 'alert', label: '교정', color: 'var(--warm)', cls: 'lvl-alert' };
}

function formatDuration(ms) {
  const sec = Math.floor(ms / 1000);
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  const s = sec % 60;
  if (h > 0) return `${h}시간 ${m}분`;
  if (m > 0) return `${m}분 ${s}초`;
  return `${s}초`;
}

function dateKey(d) {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
}
function fmtShortDate(d) {
  return `${d.getFullYear()}.${String(d.getMonth() + 1).padStart(2, '0')}.${String(d.getDate()).padStart(2, '0')}`;
}
function fmtTinyDate(d) {
  return `${d.getMonth() + 1}.${String(d.getDate()).padStart(2, '0')}`;
}

class AxisWebApp {
  constructor() {
    this.settings = loadSettings();
    this.sessions = loadSessions();
    this.examples = [];
    this.mesh = null;
    this.stage3d = null;
    this.exStage3d = null;
    this.nudgeStage3d = null;
    this.camera = new WebCameraEngine();

    this.activeNav = 'camera'; // camera | reports | settings | examples
    this.exIndex = 1;
    this.liveActive = false;
    this.calStage = 'idle'; // idle | frame | still | ready
    this.calSamples = [];
    this.calStartMs = 0;
    this.calNeckOnly = false;
    this.baseline = null;
    this.relative = true;
    this.showPip = true;
    this.currentPose = uprightPose();
    this.sustainedMs = 0;
    this.nudgeOpen = false;
    this.snoozeUntil = 0;
    this.liveSessionStart = 0;
    this.liveObservedMs = 0;
    this.liveOverMs = [0, 0, 0, 0, 0, 0, 0];
    this.liveValidMs = [0, 0, 0, 0, 0, 0, 0];
    this.livePeakDeg = [0, 0, 0, 0, 0, 0, 0];
    this.liveNudgesShown = 0;
    this.liveNudgesRec = 0;

    // Report period + Full Interactive Calendar state
    this.repPeriod = 1; // 0=오늘, 1=최근 7일, 2=최근 30일, 3=달력 지정
    const today = new Date();
    today.setHours(0, 0, 0, 0);
    this.calViewYear = today.getFullYear();
    this.calViewMonth = today.getMonth();
    this.calYmOpen = false;
    this.calOpen = false;
    this.calStart = new Date(today.getFullYear(), today.getMonth(), today.getDate() - 13);
    this.calEnd = new Date(today);
    this.calDraftStart = new Date(this.calStart);
    this.calDraftEnd = new Date(this.calEnd);
    this.calAllTime = false;

    this.startedAt = performance.now();
  }

  async init() {
    this.applyTheme(this.settings.dark, false);
    this._bindBootSplash();
    this._bindHeader();
    this._bindCameraControls();
    this._bindReports();
    this._bindSettings();
    this._bindExamples();
    this._bindNudgePopup();
    this._bindModals();

    const [mesh, rawCases] = await Promise.all([
      loadAxisMesh(),
      fetch('assets/pose-cases-v1.json').then((r) => r.json()),
    ]);
    this.mesh = mesh;
    this.examples = rawCases.map((c) => poseFromSample(c));

    this.stage3d = new AxisStage3D(document.getElementById('stage-canvas'), mesh, { yaw: 42, tilt: 6 });
    this.exStage3d = new AxisStage3D(document.getElementById('ex-canvas'), mesh, { yaw: 56, tilt: 7 });
    this.nudgeStage3d = new AxisStage3D(document.getElementById('nudge-canvas'), mesh, {
      interactive: false,
      yaw: 58,
      tilt: 6,
      zoom: 1.08,
    });
    this._syncStageTheme();
    this._renderExamplesStrip();
    this._renderReports();
    this._syncSettingsUI();
    this._refreshCameraDevices();

    const tick = (now) => {
      requestAnimationFrame(tick);
      const t = (now - this.startedAt) * 0.001;
      if (this.activeNav === 'camera') {
        let pose = this.currentPose;
        if (!this.liveActive) {
          const wave = Math.pow(0.5 - 0.5 * Math.cos(t * 0.68), 1.5) * 0.52;
          pose = blendPose(this.examples[0], this.examples[1], wave);
        }
        this.stage3d.showOutline = this.settings.showOutline;
        this.stage3d.mirror = this.settings.mirror;
        this.stage3d.render(pose, uprightPose());
      } else if (this.activeNav === 'examples') {
        const pose = this.examples[this.exIndex] || uprightPose();
        this.exStage3d.showOutline = true;
        this.exStage3d.mirror = this.settings.mirror;
        this.exStage3d.render(pose, uprightPose());
      }
      if (this.nudgeOpen && this.settings.nudgeMode === 0) {
        const pulse = 0.5 + 0.5 * Math.sin(t * 2.2);
        const np = blendPose(this.examples[1], this.examples[0], pulse * 0.35);
        this.nudgeStage3d.render(np, uprightPose());
      }
    };
    requestAnimationFrame(tick);
  }

  saveSettings() {
    localStorage.setItem(STORE_KEY_SETTINGS, JSON.stringify(this.settings));
  }
  saveSessions() {
    localStorage.setItem(STORE_KEY_SESSIONS, JSON.stringify(this.sessions));
  }

  _syncStageTheme() {
    const d = this.settings.dark;
    if (this.stage3d) this.stage3d.dark = d;
    if (this.exStage3d) this.exStage3d.dark = d;
    if (this.nudgeStage3d) this.nudgeStage3d.dark = d;
  }

  applyTheme(dark, withWipe = false, origin = null) {
    const commit = () => {
      this.settings.dark = dark;
      document.documentElement.setAttribute('data-theme', dark ? 'dark' : 'light');
      document.getElementById('theme-icon-sun').classList.toggle('is-hidden', dark);
      document.getElementById('theme-icon-moon').classList.toggle('is-hidden', !dark);
      document.getElementById('theme-toggle-btn').title = dark ? '라이트 모드로 전환' : '다크 모드로 전환';
      const togDark = document.getElementById('tog-dark');
      if (togDark) togDark.checked = dark;
      this._syncStageTheme();
      this.saveSettings();
    };

    if (withWipe && document.startViewTransition) {
      const x = origin ? origin.x : window.innerWidth - 180;
      const y = origin ? origin.y : 35;
      const maxR = Math.hypot(Math.max(x, window.innerWidth - x), Math.max(y, window.innerHeight - y));
      document.documentElement.style.setProperty('--wipe-x', `${x}px`);
      document.documentElement.style.setProperty('--wipe-y', `${y}px`);
      document.documentElement.style.setProperty('--wipe-r', `${Math.ceil(maxR)}px`);
      document.startViewTransition(commit);
    } else {
      commit();
    }
  }

  _bindBootSplash() {
    const splash = document.getElementById('boot-splash');
    const dismiss = () => splash.classList.add('is-done');
    splash.addEventListener('click', dismiss);
    this._bootTimer = setTimeout(dismiss, 2150);
  }

  replaySplash() {
    clearTimeout(this._bootTimer);
    const splash = document.getElementById('boot-splash');
    splash.classList.remove('is-done');
    const stage = splash.querySelector('.boot-stage');
    const clone = stage.cloneNode(true);
    stage.replaceWith(clone);
    this._bootTimer = setTimeout(() => splash.classList.add('is-done'), 2150);
  }

  setNav(name) {
    this.activeNav = name;
    document.querySelectorAll('.page-view').forEach((v) => v.classList.remove('is-active'));
    document.getElementById(`view-${name}`).classList.add('is-active');

    const capsule = document.getElementById('nav-capsule');
    const tabs = [...capsule.querySelectorAll('.nav-tab')];
    const idx = ['camera', 'reports', 'settings'].indexOf(name);
    capsule.classList.toggle('is-none', idx < 0);
    tabs.forEach((b, i) => b.classList.toggle('is-active', i === idx));
    if (idx >= 0) {
      document.getElementById('nav-slider-pill').style.transform = `translateX(${idx * 100}%)`;
    }
    if (name === 'reports') this._renderReports();
    if (name === 'examples') this._renderExampleMetrics();
  }

  _bindHeader() {
    document.getElementById('brand-btn').addEventListener('click', () => this.replaySplash());
    document.querySelectorAll('.nav-tab').forEach((btn) => {
      btn.addEventListener('click', () => this.setNav(btn.dataset.nav));
    });
    document.getElementById('theme-toggle-btn').addEventListener('click', (e) => {
      const r = e.currentTarget.getBoundingClientRect();
      this.applyTheme(!this.settings.dark, true, { x: r.left + r.width / 2, y: r.top + r.height / 2 });
    });
    document.getElementById('fullscreen-btn').addEventListener('click', () => {
      if (!document.fullscreenElement) document.documentElement.requestFullscreen?.();
      else document.exitFullscreen?.();
    });
    document.getElementById('go-examples-link').addEventListener('click', () => this.setNav('examples'));
    document.getElementById('ex-back-home-btn').addEventListener('click', () => this.setNav('camera'));
  }

  async _refreshCameraDevices() {
    const sel = document.getElementById('camera-select');
    const devs = await this.camera.listDevices();
    sel.innerHTML = '';
    if (!devs.length) {
      sel.innerHTML = '<option value="">기본 웹캠 자동 선택</option>';
      return;
    }
    devs.forEach((d) => {
      const opt = document.createElement('option');
      opt.value = d.id;
      opt.textContent = d.label;
      sel.appendChild(opt);
    });
  }

  _bindCameraControls() {
    const bindSeg = (id, stageRef) => {
      const el = document.getElementById(id);
      const bg = el.querySelector('.seg-active-bg');
      const items = [...el.querySelectorAll('.seg-item')];
      const presets = [[0, 0], [42, 6], [90, 0]];
      const setIdx = (i) => {
        items.forEach((b, k) => b.classList.toggle('is-active', k === i));
        bg.style.transform = `translateX(${i * 100}%)`;
        const st = stageRef();
        if (st) st.setPreset(presets[i][0], presets[i][1]);
      };
      setIdx(1);
      items.forEach((b, i) => b.addEventListener('click', () => setIdx(i)));
    };
    bindSeg('stage-view-seg', () => this.stage3d);
    bindSeg('ex-view-seg', () => this.exStage3d);

    document.getElementById('camera-rescan-btn').addEventListener('click', () => this._refreshCameraDevices());
    document.getElementById('home-mirror-btn').addEventListener('click', () => {
      this.settings.mirror = !this.settings.mirror;
      this.saveSettings();
      this._syncSettingsUI();
    });
    document.getElementById('home-nudge-btn').addEventListener('click', () => this.showNudge(true));
    document.getElementById('live-preview-nudge-btn').addEventListener('click', () => this.showNudge(true));
    document.getElementById('home-angle-seg').querySelectorAll('.seg-opt').forEach((b) => {
      b.addEventListener('click', () => {
        b.parentElement.querySelectorAll('.seg-opt').forEach((x) => x.classList.remove('is-active'));
        b.classList.add('is-active');
      });
    });

    document.getElementById('start-measure-btn').addEventListener('click', () => this.startLiveCamera());
    document.getElementById('live-stop-btn').addEventListener('click', () => this.stopLiveCamera());
    document.getElementById('live-pause-btn').addEventListener('click', (e) => {
      const next = !this.camera.paused;
      this.camera.pause(next);
      e.currentTarget.textContent = next ? '이어서 측정' : '일시 중지';
      document.getElementById('live-status-label').textContent = next ? '일시 중지' : '실시간 분석';
    });
    document.getElementById('live-recal-btn').addEventListener('click', () => {
      this.calStage = 'frame';
      this.baseline = null;
      document.getElementById('cal-overlay').classList.remove('is-hidden');
      document.getElementById('cal-progress-wrap').classList.add('is-hidden');
      document.getElementById('cal-title').textContent = '귀와 어깨가 보이도록 앉아 주세요';
    });

    document.getElementById('cal-start-btn').addEventListener('click', () => this._beginCalibration(false));
    document.getElementById('cal-neck-only-btn').addEventListener('click', () => this._beginCalibration(true));
    document.getElementById('btn-reset-view').addEventListener('click', () => {
      this.stage3d.setPreset(0, 0);
      this.stage3d.zoom = 1;
    });
    document.getElementById('btn-toggle-outline').addEventListener('click', (e) => {
      this.settings.showOutline = !this.settings.showOutline;
      e.currentTarget.classList.toggle('is-on', this.settings.showOutline);
      this.saveSettings();
      this._syncSettingsUI();
    });
    document.getElementById('btn-toggle-pip').addEventListener('click', (e) => {
      this.showPip = !this.showPip;
      e.currentTarget.classList.toggle('is-on', this.showPip);
      e.currentTarget.textContent = this.showPip ? '영상 숨김' : '영상 보기';
      document.getElementById('live-pip-wrap').classList.toggle('is-hidden', !this.showPip);
    });
    document.getElementById('live-rel-btn').addEventListener('click', (e) => {
      this.relative = !this.relative;
      e.currentTarget.classList.toggle('is-active', this.relative);
      e.currentTarget.textContent = this.relative ? '개인 기준 보기' : '수직 기준 보기';
      document.getElementById('live-mode-tag').textContent = this.relative ? '개인 기준 대비' : '수직 기준';
    });
    document.getElementById('details-accordion-btn').addEventListener('click', () => {
      const body = document.getElementById('details-body');
      const hidden = body.classList.toggle('is-hidden');
      document.getElementById('details-arrow').textContent = hidden ? '▼' : '▲';
    });
  }

  async startLiveCamera() {
    const errBox = document.getElementById('camera-error-box');
    errBox.classList.add('is-hidden');
    const startBtn = document.getElementById('start-measure-btn');
    startBtn.disabled = true;
    startBtn.querySelector('span').textContent = '카메라 · AI 모델 준비 중...';

    const video = document.getElementById('webcam-video');
    const deviceId = document.getElementById('camera-select').value;
    const hzMs = () => [450, 100, 100, 33][this.settings.speedStop] || 100;

    try {
      await this.camera.start(
        video,
        deviceId,
        hzMs,
        (sample) => this._onCameraSample(sample),
        (msg) => {
          errBox.textContent = msg;
          errBox.classList.remove('is-hidden');
        }
      );
      this.liveActive = true;
      this.calStage = 'frame';
      this.baseline = null;
      this.sustainedMs = 0;
      this.liveSessionStart = Math.floor(Date.now() / 1000);
      this.liveObservedMs = 0;
      this.liveOverMs = [0, 0, 0, 0, 0, 0, 0];
      this.liveValidMs = [0, 0, 0, 0, 0, 0, 0];
      this.livePeakDeg = [0, 0, 0, 0, 0, 0, 0];
      this.liveNudgesShown = 0;
      this.liveNudgesRec = 0;

      document.getElementById('live-page-bar').classList.remove('is-hidden');
      document.getElementById('idle-launch-view').classList.add('is-hidden');
      document.getElementById('live-metrics-view').classList.remove('is-hidden');
      document.getElementById('stage-hud-left').classList.add('is-hidden');
      document.getElementById('stage-live-status').classList.remove('is-hidden');
      document.getElementById('stage-idle-hint').classList.add('is-hidden');
      document.getElementById('cal-overlay').classList.remove('is-hidden');
      document.getElementById('live-status-label').textContent = '구도 확인';
      this._refreshCameraDevices();
    } catch {
      // Error already surfaced
    } finally {
      startBtn.disabled = false;
      startBtn.querySelector('span').textContent = '실시간 자세 측정 시작';
    }
  }

  _beginCalibration(neckOnly) {
    this.calNeckOnly = neckOnly;
    this.calStage = 'still';
    this.calSamples = [];
    this.calStartMs = performance.now();
    document.getElementById('cal-progress-wrap').classList.remove('is-hidden');
    document.getElementById('cal-title').textContent = '2초간 편안한 바른 자세로 유지해 주세요';
    document.getElementById('live-status-label').textContent = '보정 중';
  }

  _onCameraSample(sample) {
    const video = document.getElementById('webcam-video');
    // Draw live preview canvas (framing overlay or PiP overlay)
    if (this.calStage === 'frame' || this.calStage === 'still') {
      const c = document.getElementById('cal-preview-canvas');
      if (video.videoWidth && c) {
        c.width = video.videoWidth; c.height = video.videoHeight;
        const ctx = c.getContext('2d');
        ctx.save();
        if (this.settings.mirror) { ctx.translate(c.width, 0); ctx.scale(-1, 1); }
        ctx.drawImage(video, 0, 0, c.width, c.height);
        ctx.restore();
        this._drawKeypoints(ctx, c.width, c.height, sample.uv);
      }
      if (this.calStage === 'still') {
        if (sample.neck) this.calSamples.push(sample);
        const pct = Math.min(100, ((performance.now() - this.calStartMs) / 2000) * 100);
        document.getElementById('cal-progress-bar').style.width = `${pct}%`;
        if (pct >= 100) {
          this.baseline = this.calSamples.length ? this.calSamples[this.calSamples.length - 1] : sample;
          this.calStage = 'ready';
          document.getElementById('cal-overlay').classList.add('is-hidden');
          document.getElementById('live-recal-btn').classList.remove('is-hidden');
          document.getElementById('stage-bottom-bar').classList.remove('is-hidden');
          document.getElementById('live-pip-wrap').classList.toggle('is-hidden', !this.showPip);
          document.getElementById('live-status-label').textContent = '전체 인식';
          this.stage3d.setPreset(0, 0);
        }
      }
      return;
    }

    // Active Live Tracking
    const pipOv = document.getElementById('webcam-overlay');
    if (this.showPip && video.videoWidth && pipOv) {
      pipOv.width = video.videoWidth; pipOv.height = video.videoHeight;
      const ctx = pipOv.getContext('2d');
      ctx.clearRect(0, 0, pipOv.width, pipOv.height);
      this._drawKeypoints(ctx, pipOv.width, pipOv.height, sample.uv);
      video.style.transform = this.settings.mirror ? 'scaleX(-1)' : 'none';
    }

    const basePose = poseFromSample(sample);
    if (this.relative && this.baseline?.neck && basePose.neck) {
      const bNeck = this.baseline.neck;
      const dn = [basePose.neck[0] - bNeck[0], 0.2, basePose.neck[2] - bNeck[2]];
      const nL = Math.hypot(...dn) || 0.2;
      basePose.neck = [dn[0] * (0.2 / nL), dn[1] * (0.2 / nL), dn[2] * (0.2 / nL)];
      basePose.neckDeg = (Math.atan2(Math.hypot(basePose.neck[0], basePose.neck[2]), basePose.neck[1]) * 180) / Math.PI;
      basePose.load = { lower: basePose.neck, upper: basePose.neck };
    }
    if (this.calNeckOnly) basePose.trunk = [0, 0.5, 0];
    this.currentPose = basePose;

    const dt = [450, 100, 100, 33][this.settings.speedStop] || 100;
    this.liveObservedMs += dt;
    const neckDeg = basePose.neckDeg ?? 0;
    const trunkDeg = basePose.trunkDeg ?? 0;
    const tiltDeg = Math.abs(basePose.tiltDeg ?? 0);
    const vals = [neckDeg, Math.abs(basePose.pitch ?? 0), trunkDeg, tiltDeg, neckDeg * 0.4, trunkDeg * 0.4, tiltDeg];
    let anyOver = false;
    for (let i = 0; i < 7; i++) {
      this.liveValidMs[i] += dt;
      this.livePeakDeg[i] = Math.max(this.livePeakDeg[i], vals[i]);
      if (this.settings.enabled[i] && vals[i] > this.settings.limits[i]) {
        this.liveOverMs[i] += dt;
        anyOver = true;
      }
    }

    // 30-second sustained deviation detector
    const npBox = document.getElementById('live-nudge-progress');
    if (anyOver) {
      this.sustainedMs = Math.min(30000, this.sustainedMs + dt);
      if (this.sustainedMs > 3000 && Date.now() > this.snoozeUntil) {
        npBox.classList.remove('is-hidden');
        document.getElementById('np-text').textContent = `자세 이탈 지속 중 · ${Math.round(this.sustainedMs / 1000)}초 / 30초`;
        document.getElementById('np-fill').style.width = `${(this.sustainedMs / 30000) * 100}%`;
      }
      if (this.sustainedMs >= 30000 && !this.nudgeOpen && Date.now() > this.snoozeUntil && this.settings.nudgeMode !== 2) {
        this.liveNudgesShown += 1;
        this.showNudge(false);
      }
    } else {
      this.sustainedMs = Math.max(0, this.sustainedMs - dt * 2.5);
      if (this.sustainedMs < 1000) npBox.classList.add('is-hidden');
      if (this.nudgeOpen && this.sustainedMs === 0) {
        this.liveNudgesRec += 1;
        this.hideNudge();
      }
    }

    this._updateLiveMetricsUI(basePose);
  }

  _drawKeypoints(ctx, w, h, uv) {
    if (!uv) return;
    Object.entries(uv).forEach(([k, [u, v]]) => {
      const px = (this.settings.mirror ? 1 - u : u) * w;
      const py = v * h;
      ctx.beginPath();
      ctx.arc(px, py, 4.5, 0, Math.PI * 2);
      ctx.fillStyle = k.startsWith('ear') ? '#4ef0d4' : k.startsWith('shoulder') ? '#ffffff' : '#95c8ff';
      ctx.fill();
    });
  }

  _updateLiveMetricsUI(pose) {
    const neck = pose.neckDeg ?? 0;
    const trunk = pose.trunkDeg ?? 0;
    const tilt = Math.abs(pose.tiltDeg ?? 0);
    const ratio = Math.max(neck / this.settings.limits[0], trunk / this.settings.limits[2], tilt / this.settings.limits[3]);
    const score = Math.round(Math.max(25, Math.min(100, 100 - ratio * 22)));
    const lvl = scoreLevel(score);

    document.getElementById('live-score-num').textContent = score;
    const arc = document.getElementById('live-ring-arc');
    arc.style.strokeDashoffset = 245.04 * (1 - score / 100);
    arc.style.stroke = lvl.color;

    const pill = document.getElementById('live-level-pill');
    pill.textContent = lvl.label;
    pill.className = `level-pill ${lvl.cls}`;
    document.getElementById('live-headline').textContent =
      score >= 85 ? '바른 자세를 잘 유지하고 있어요' : score >= 65 ? '목이나 어깨가 조금 기울고 있어요' : '고개가 앞으로 많이 나왔어요';
    document.getElementById('live-advice').textContent =
      score >= 85 ? '지금처럼 어깨에 힘을 빼고 정면을 유지해 보세요.' : '턱을 가볍게 당기고 파란 기준 윤곽에 맞춰 보세요.';

    const setZone = (id, deg, lim, okText, badText, centered = false) => {
      const card = document.getElementById(id);
      const r = Math.min(1, deg / (lim * 2));
      const zl = deg > lim * 1.4 ? scoreLevel(55) : deg > lim ? scoreLevel(75) : scoreLevel(95);
      card.querySelector('.zone-summary').textContent = deg > lim ? `${badText} ${deg.toFixed(1)}°` : okText;
      const zp = card.querySelector('.level-pill');
      zp.textContent = zl.label; zp.className = `level-pill ${zl.cls}`;
      const fill = card.querySelector('.zone-bar-fill');
      fill.style.background = zl.color;
      if (centered) {
        const w = Math.max(6, r * 44);
        fill.style.left = `${50 - w / 2}%`;
        fill.style.width = `${w}%`;
      } else {
        fill.style.width = `${Math.max(10, r * 100)}%`;
      }
    };
    setZone('zone-neck', neck, this.settings.limits[0], '안정적', '앞쪽 기울기');
    setZone('zone-shoulder', tilt, this.settings.limits[3], '수평 유지', '높이 차이', true);
    setZone('zone-trunk', trunk, this.settings.limits[2], '바른 정렬', '상체 기울기');

    document.getElementById('det-neck').textContent = `${neck.toFixed(1)}°`;
    document.getElementById('det-trunk').textContent = `${trunk.toFixed(1)}°`;
    document.getElementById('det-tilt').textContent = `${(pose.tiltDeg ?? 0).toFixed(1)}°`;
    document.getElementById('det-pitch').textContent = `${(pose.pitch ?? 0).toFixed(1)}°`;
    document.getElementById('det-lever').textContent = Math.sin((neck * Math.PI) / 180).toFixed(2);
  }

  stopLiveCamera() {
    this.camera.stop();
    if (this.liveActive && this.settings.saveSessions && this.liveObservedMs >= 5000) {
      const nextId = (this.sessions.reduce((m, s) => Math.max(m, s.id), 0) || 0) + 1;
      this.sessions.push({
        id: nextId,
        startedUnix: this.liveSessionStart || Math.floor(Date.now() / 1000),
        observedMs: this.liveObservedMs,
        validMs: [...this.liveValidMs],
        overMs: [...this.liveOverMs],
        peakDeg: [...this.livePeakDeg],
        nudgesShown: this.liveNudgesShown,
        nudgesRecovered: this.liveNudgesRec,
        mode: this.calNeckOnly ? '목만 측정' : '정면·사선 3D',
      });
      this.saveSessions();
    }
    this.liveActive = false;
    this.calStage = 'idle';
    this.hideNudge();
    document.getElementById('live-page-bar').classList.add('is-hidden');
    document.getElementById('idle-launch-view').classList.remove('is-hidden');
    document.getElementById('live-metrics-view').classList.add('is-hidden');
    document.getElementById('stage-hud-left').classList.remove('is-hidden');
    document.getElementById('stage-live-status').classList.add('is-hidden');
    document.getElementById('stage-idle-hint').classList.remove('is-hidden');
    document.getElementById('stage-bottom-bar').classList.add('is-hidden');
    document.getElementById('cal-overlay').classList.add('is-hidden');
    document.getElementById('live-pip-wrap').classList.add('is-hidden');
    document.getElementById('live-recal-btn').classList.add('is-hidden');
    this.stage3d.setPreset(42, 6);
  }

  // ==================== REPORTS + FULL INTERACTIVE CALENDAR PICKER ====================
  _bindReports() {
    document.getElementById('rep-period-seg').querySelectorAll('.seg-opt').forEach((btn) => {
      btn.addEventListener('click', () => {
        this.repPeriod = Number(btn.dataset.period);
        this._setCalendarOpen(false);
        this._renderReports();
      });
    });

    const calBtn = document.getElementById('rep-custom-btn');
    calBtn.addEventListener('click', (e) => {
      e.stopPropagation();
      this._setCalendarOpen(!this.calOpen);
    });
    document.addEventListener('click', (e) => {
      if (this.calOpen && !e.target.closest('.spring-dd-anchor')) this._setCalendarOpen(false);
    });
    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') {
        this._setCalendarOpen(false);
        document.getElementById('install-modal').classList.add('is-hidden');
        document.getElementById('guide-modal').classList.add('is-hidden');
      }
    });

    document.getElementById('cal-prev-year').addEventListener('click', () => { this.calViewYear--; this._renderCalendar(); });
    document.getElementById('cal-next-year').addEventListener('click', () => { this.calViewYear++; this._renderCalendar(); });
    document.getElementById('cal-prev-month').addEventListener('click', () => {
      this.calViewMonth--;
      if (this.calViewMonth < 0) { this.calViewMonth = 11; this.calViewYear--; }
      this._renderCalendar();
    });
    document.getElementById('cal-next-month').addEventListener('click', () => {
      this.calViewMonth++;
      if (this.calViewMonth > 11) { this.calViewMonth = 0; this.calViewYear++; }
      this._renderCalendar();
    });
    document.getElementById('cal-ym-toggle').addEventListener('click', () => {
      this.calYmOpen = !this.calYmOpen;
      this._renderCalendar();
    });
    document.getElementById('cal-yr-dec').addEventListener('click', () => { this.calViewYear--; this._renderCalendar(); });
    document.getElementById('cal-yr-inc').addEventListener('click', () => { this.calViewYear++; this._renderCalendar(); });
    document.getElementById('cal-all-btn').addEventListener('click', () => {
      this.calAllTime = true;
      this.repPeriod = 3;
      this._setCalendarOpen(false);
      this._renderReports();
    });
    document.getElementById('cal-apply-btn').addEventListener('click', () => {
      if (this.calDraftStart) {
        this.calAllTime = false;
        this.calStart = new Date(this.calDraftStart);
        this.calEnd = new Date(this.calDraftEnd || this.calDraftStart);
        if (this.calEnd < this.calStart) [this.calStart, this.calEnd] = [this.calEnd, this.calStart];
        this.repPeriod = 3;
        this._setCalendarOpen(false);
        this._renderReports();
      }
    });

    document.getElementById('rep-nudge-btn').addEventListener('click', () => this.showNudge(true));
    document.getElementById('rep-csv-btn').addEventListener('click', () => this._exportCSV());
    document.getElementById('rep-save-toggle').addEventListener('click', () => {
      this.settings.saveSessions = !this.settings.saveSessions;
      this.saveSettings();
      this._syncSettingsUI();
      this._renderReports();
    });
    document.getElementById('rep-clear-btn').addEventListener('click', () => {
      this.sessions = [];
      this.saveSessions();
      this._renderReports();
    });
    document.getElementById('rep-demo-seed-btn').addEventListener('click', () => {
      this.sessions = makeSampleSessions();
      this.saveSessions();
      this._renderReports();
    });
  }

  _setCalendarOpen(open) {
    this.calOpen = open;
    const pop = document.getElementById('rep-cal-popover');
    pop.classList.toggle('is-open', open);
    pop.setAttribute('aria-hidden', String(!open));
    document.getElementById('rep-custom-btn').classList.toggle('is-active', open || this.repPeriod === 3);
    if (open) {
      this.calYmOpen = false;
      this.calDraftStart = new Date(this.calStart);
      this.calDraftEnd = new Date(this.calEnd);
      this._renderCalendar();
    }
  }

  _renderCalendar() {
    document.getElementById('cal-ym-toggle').textContent = `${this.calViewYear}년 ${this.calViewMonth + 1}월`;
    document.getElementById('cal-day-view').classList.toggle('is-hidden', this.calYmOpen);
    document.getElementById('cal-ym-view').classList.toggle('is-hidden', !this.calYmOpen);

    if (this.calYmOpen) {
      document.getElementById('cal-yr-num').textContent = `${this.calViewYear}년`;
      const mg = document.getElementById('cal-months-grid');
      mg.innerHTML = '';
      for (let m = 0; m < 12; m++) {
        const b = document.createElement('button');
        b.type = 'button';
        b.className = `cal-month-btn ${m === this.calViewMonth ? 'is-cur' : ''}`;
        b.textContent = `${m + 1}월`;
        b.addEventListener('click', () => {
          this.calViewMonth = m;
          this.calYmOpen = false;
          this._renderCalendar();
        });
        mg.appendChild(b);
      }
      return;
    }

    const sessionDays = new Set(
      this.sessions.map((s) => dateKey(new Date(s.startedUnix * 1000)))
    );
    const grid = document.getElementById('cal-days-grid');
    grid.innerHTML = '';
    const first = new Date(this.calViewYear, this.calViewMonth, 1);
    const startDow = first.getDay();
    const startCell = new Date(this.calViewYear, this.calViewMonth, 1 - startDow);
    const todayKey = dateKey(new Date());
    const s0 = this.calDraftStart ? this.calDraftStart.getTime() : null;
    const s1 = this.calDraftEnd ? this.calDraftEnd.getTime() : s0;
    const lo = s0 !== null && s1 !== null ? Math.min(s0, s1) : null;
    const hi = s0 !== null && s1 !== null ? Math.max(s0, s1) : null;

    for (let i = 0; i < 42; i++) {
      const d = new Date(startCell.getFullYear(), startCell.getMonth(), startCell.getDate() + i);
      const t = d.getTime();
      const k = dateKey(d);
      const b = document.createElement('button');
      b.type = 'button';
      const classes = ['cal-day'];
      if (d.getMonth() !== this.calViewMonth) classes.push('is-out');
      if (k === todayKey) classes.push('is-today');
      if (lo !== null && t === lo || hi !== null && t === hi) classes.push('is-edge');
      else if (lo !== null && hi !== null && t > lo && t < hi) classes.push('is-in-range');
      b.className = classes.join(' ');
      b.innerHTML = `<span>${d.getDate()}</span>${sessionDays.has(k) ? '<i class="day-dot"></i>' : ''}`;
      b.addEventListener('click', () => {
        if (!this.calDraftStart || (this.calDraftStart && this.calDraftEnd)) {
          this.calDraftStart = new Date(d);
          this.calDraftEnd = null;
        } else {
          this.calDraftEnd = new Date(d);
          if (this.calDraftEnd < this.calDraftStart) {
            [this.calDraftStart, this.calDraftEnd] = [this.calDraftEnd, this.calDraftStart];
          }
        }
        this._renderCalendar();
      });
      grid.appendChild(b);
    }

    const rTxt = document.getElementById('cal-range-text');
    if (this.calDraftStart && this.calDraftEnd) {
      rTxt.textContent = `${fmtShortDate(this.calDraftStart)} ~ ${fmtShortDate(this.calDraftEnd)}`;
    } else if (this.calDraftStart) {
      rTxt.textContent = `${fmtShortDate(this.calDraftStart)} ~ 종료일`;
    } else {
      rTxt.textContent = '시작일·종료일 선택';
    }
  }

  _filteredSessions() {
    const now = Math.floor(Date.now() / 1000);
    const day = 86400;
    if (this.repPeriod === 0) return this.sessions.filter((s) => s.startedUnix >= now - day);
    if (this.repPeriod === 1) return this.sessions.filter((s) => s.startedUnix >= now - 7 * day);
    if (this.repPeriod === 2) return this.sessions.filter((s) => s.startedUnix >= now - 30 * day);
    if (this.calAllTime) return [...this.sessions];
    const lo = Math.floor(this.calStart.getTime() / 1000);
    const hi = Math.floor(this.calEnd.getTime() / 1000) + day - 1;
    return this.sessions.filter((s) => s.startedUnix >= lo && s.startedUnix <= hi);
  }

  _renderReports() {
    document.getElementById('rep-period-seg').querySelectorAll('.seg-opt').forEach((b) => {
      b.classList.toggle('is-active', Number(b.dataset.period) === this.repPeriod);
    });
    const customBtn = document.getElementById('rep-custom-btn');
    customBtn.classList.toggle('is-active', this.calOpen || this.repPeriod === 3);
    document.getElementById('rep-custom-label').textContent =
      this.repPeriod === 3
        ? (this.calAllTime ? '전체 기간' : `${fmtTinyDate(this.calStart)}–${fmtTinyDate(this.calEnd)}`)
        : '기간 설정';

    const filtered = this._filteredSessions();
    const caption =
      this.repPeriod === 0 ? '오늘 (최근 24시간)' :
      this.repPeriod === 1 ? '최근 7일 주간 추세' :
      this.repPeriod === 2 ? '최근 30일 월간 습관' :
      this.calAllTime ? '전체 누적 기록' : `${fmtShortDate(this.calStart)} ~ ${fmtShortDate(this.calEnd)}`;
    document.getElementById('rep-period-caption').textContent = `${caption} · 세션 ${filtered.length}건`;

    const totalObs = filtered.reduce((a, s) => a + s.observedMs, 0);
    const shown = filtered.reduce((a, s) => a + s.nudgesShown, 0);
    const rec = filtered.reduce((a, s) => a + s.nudgesRecovered, 0);
    const av = [0, 0, 0, 0, 0, 0, 0], ao = [0, 0, 0, 0, 0, 0, 0], ap = [0, 0, 0, 0, 0, 0, 0];
    filtered.forEach((s) => {
      for (let i = 0; i < 7; i++) {
        av[i] += s.validMs[i]; ao[i] += s.overMs[i]; ap[i] = Math.max(ap[i], s.peakDeg[i]);
      }
    });
    const maxRatio = av.reduce((m, v, i) => (v > 0 ? Math.max(m, ao[i] / v) : m), 0);
    const score = totalObs > 0 ? Math.round(Math.max(0.25, Math.min(1, 1 - maxRatio * 1.15)) * 100) : null;
    const lvl = scoreLevel(score);

    document.getElementById('rep-score-num').textContent = score ?? '—';
    const arc = document.getElementById('rep-ring-arc');
    arc.style.strokeDashoffset = 245.04 * (1 - (score ?? 0) / 100);
    arc.style.stroke = lvl.color;
    document.getElementById('rep-headline').textContent =
      score === null ? `${caption}에 측정된 기록이 아직 없어요` :
      score >= 85 ? '선택 기간 동안 바른 자세 습관이 아주 잘 유지됐어요' : '머리 전방 자세를 한 번 더 신경 써 보세요';
    document.getElementById('rep-summary').textContent =
      totalObs > 0
        ? `총 관측 ${formatDuration(totalObs)} · 3D 넛지 복귀율 ${shown ? Math.round((rec / shown) * 100) : 100}% (${rec}/${shown}) · 세션 ${filtered.length}건`
        : '실시간 측정을 마치거나 상단의 샘플 데이터 채우기를 눌러 기간별 그래프를 확인해 보세요.';

    const saveBtn = document.getElementById('rep-save-toggle');
    saveBtn.textContent = this.settings.saveSessions ? '자동 저장 켜짐' : '저장 꺼짐';
    saveBtn.classList.toggle('is-on', this.settings.saveSessions);

    // Period-tailored Left Visualization
    const viz = document.getElementById('rep-viz-container');
    const now = Math.floor(Date.now() / 1000);
    if (this.repPeriod === 0) {
      const slots = ['새벽', '오전', '점심', '오후', '저녁', '밤'];
      const bSum = [0, 0, 0, 0, 0, 0], bCnt = [0, 0, 0, 0, 0, 0];
      filtered.forEach((s) => {
        const bi = Math.min(5, Math.floor(new Date(s.startedUnix * 1000).getHours() / 4));
        bSum[bi] += sessionScore(s); bCnt[bi]++;
      });
      viz.innerHTML = `
        <div class="card-head-row"><h3>오늘의 시간대별 자세 흐름</h3><span class="txt-dim" style="font-size:11.8px">6개 시간대 집중도</span></div>
        <div class="chart-box"><div class="bar-chart" style="grid-template-columns:repeat(6,1fr)">
          ${slots.map((lb, i) => {
            const sc = bCnt[i] ? Math.round(bSum[i] / bCnt[i]) : null;
            const lv = scoreLevel(sc);
            return `<div class="bar-col"><span class="bar-val" style="color:${lv.color}">${sc ? sc + '점' : ''}</span>
              <div class="bar-pillar" style="height:${sc ? Math.max(16, sc) : 6}%;background:${sc ? lv.color : 'var(--cloud)'}"></div>
              <span class="bar-lbl">${lb}</span></div>`;
          }).join('')}
        </div></div>
        <h3 style="font-size:14.5px;margin-bottom:10px">오늘의 핵심 3부위 체크</h3>
        <div class="zone-list">
          ${[['목 · 고개', [0, 1, 4, 6], '턱을 가볍게 당겨 모니터를 정면으로 보세요'],
             ['어깨 균형', [3], '양쪽 어깨에 힘을 빼고 수평을 유지해 보세요'],
             ['상체 · 허리', [2, 5], '등받이에 허리를 가볍게 기대어 중심을 잡으세요']].map(([n, idxs, tip]) => {
            const r = idxs.reduce((m, i) => av[i] > 0 ? Math.max(m, ao[i] / av[i]) : m, 0);
            const zl = totalObs === 0 ? scoreLevel(null) : r >= 0.2 ? scoreLevel(55) : r >= 0.1 ? scoreLevel(75) : scoreLevel(95);
            return `<div class="zone-card"><div class="zone-top"><div><div class="zone-name">${n}</div><div class="card-sub">${tip}</div></div>
              <div class="zone-right"><span>이탈 ${(r * 100).toFixed(1)}%</span><span class="level-pill ${zl.cls}">${zl.label}</span></div></div></div>`;
          }).join('')}
        </div>`;
    } else if (this.repPeriod === 1) {
      const dSum = Array(7).fill(0), dCnt = Array(7).fill(0);
      filtered.forEach((s) => {
        const age = Math.floor((now - s.startedUnix) / 86400);
        if (age >= 0 && age < 7) { dSum[6 - age] += sessionScore(s); dCnt[6 - age]++; }
      });
      const order = [0, 1, 2, 3, 4, 5, 6].sort((a, b) => (av[b] ? ao[b] / av[b] : -1) - (av[a] ? ao[a] / av[a] : -1));
      viz.innerHTML = `
        <div class="card-head-row"><h3>최근 7일 일별 균형 점수</h3><span class="txt-blue" style="font-size:11.8px;font-weight:700">점선: 권장 목표 80점</span></div>
        <div class="chart-box"><div class="bar-chart" style="grid-template-columns:repeat(7,1fr)"><div class="bar-goal-line"></div>
          ${dSum.map((sum, i) => {
            const sc = dCnt[i] ? Math.round(sum / dCnt[i]) : null;
            const lv = scoreLevel(sc);
            const lbl = i === 6 ? '오늘' : i === 5 ? '어제' : `${6 - i}일 전`;
            return `<div class="bar-col"><span class="bar-val" style="color:${lv.color}">${sc ?? ''}</span>
              <div class="bar-pillar" style="height:${sc ? Math.max(16, sc) : 6}%;background:${sc ? lv.color : 'var(--cloud)'}"></div>
              <span class="bar-lbl">${lbl}</span></div>`;
          }).join('')}
        </div></div>
        <h3 style="font-size:14.5px">이번 주 자주 이탈한 부위 Top 4</h3>
        <div class="rank-list">${order.slice(0, 4).map((ai, r) => {
          const rat = av[ai] > 0 ? ao[ai] / av[ai] : 0;
          const zl = av[ai] === 0 ? scoreLevel(null) : rat >= 0.2 ? scoreLevel(55) : rat >= 0.1 ? scoreLevel(75) : scoreLevel(95);
          return `<div><div class="rank-item-top"><span class="rank-item-left"><span class="rank-badge ${zl.cls}">${r + 1}</span>${AXIS_NAMES[ai]}</span>
            <span class="zone-right"><span>${(rat * 100).toFixed(1)}% · 최대 ${ap[ai].toFixed(0)}°</span><span class="level-pill ${zl.cls}">${zl.label}</span></span></div>
            <div class="rank-bar"><div style="width:${Math.max(4, rat * 100)}%;background:${zl.color}"></div></div></div>`;
        }).join('')}</div>`;
    } else if (this.repPeriod === 2) {
      const dSum = Array(30).fill(0), dCnt = Array(30).fill(0);
      filtered.forEach((s) => {
        const age = Math.floor((now - s.startedUnix) / 86400);
        if (age >= 0 && age < 30) { dSum[29 - age] += sessionScore(s); dCnt[29 - age]++; }
      });
      const active = dCnt.filter((c) => c > 0).length;
      viz.innerHTML = `
        <div class="card-head-row"><h3>최근 30일 자세 습관 히트맵 (${active}일 측정)</h3></div>
        <div class="chart-box"><div class="heatmap-grid">
          ${dSum.map((sum, i) => {
            const sc = dCnt[i] ? Math.round(sum / dCnt[i]) : null;
            const lv = scoreLevel(sc);
            return `<div class="hm-cell ${sc ? 'has-data' : ''}" style="${sc ? `background:${lv.color}` : ''}">${sc ?? (i === 29 ? '오늘' : `-${29 - i}`)}</div>`;
          }).join('')}
        </div></div>
        <h3 style="font-size:14.5px">한 달 부위별 안정도 요약</h3>
        <div class="rank-list">${AXIS_NAMES.map((name, i) => {
          const rat = av[i] > 0 ? ao[i] / av[i] : 0;
          const zl = av[i] === 0 ? scoreLevel(null) : rat >= 0.2 ? scoreLevel(55) : rat >= 0.1 ? scoreLevel(75) : scoreLevel(95);
          return `<div><div class="rank-item-top"><strong>${name}</strong><span class="zone-right"><span>${(rat * 100).toFixed(1)}%</span><span class="level-pill ${zl.cls}">${zl.label}</span></span></div>
            <div class="rank-bar"><div style="width:${Math.max(3, rat * 100)}%;background:${zl.color}"></div></div></div>`;
        }).join('')}</div>`;
    } else {
      viz.innerHTML = `
        <div class="card-head-row"><h3>${caption} · 세션 점수 추이</h3><span class="txt-dim" style="font-size:11.5px">달력 지정 범위</span></div>
        <div class="chart-box"><div class="bar-chart" style="grid-template-columns:repeat(${Math.max(1, filtered.length)},1fr)">
          ${filtered.length ? filtered.map((s) => {
            const sc = sessionScore(s);
            const lv = scoreLevel(sc);
            const dt = new Date(s.startedUnix * 1000);
            return `<div class="bar-col"><span class="bar-val" style="color:${lv.color}">${sc}</span>
              <div class="bar-pillar" style="height:${Math.max(18, sc)}%;background:${lv.color}"></div>
              <span class="bar-lbl">${fmtTinyDate(dt)}</span></div>`;
          }).join('') : '<div class="card-sub" style="margin:auto">선택한 날짜 범위에 기록된 세션이 없습니다.</div>'}
        </div></div>
        <h3 style="font-size:14.5px">전체 7축 상세 안정도 분석</h3>
        <div class="rank-list">${AXIS_NAMES.map((name, i) => {
          const rat = av[i] > 0 ? ao[i] / av[i] : 0;
          const zl = av[i] === 0 ? scoreLevel(null) : rat >= 0.2 ? scoreLevel(55) : rat >= 0.1 ? scoreLevel(75) : scoreLevel(95);
          return `<div><div class="rank-item-top"><strong>${name}</strong><span class="zone-right"><span>${(rat * 100).toFixed(1)}% · 최대 ${ap[i].toFixed(0)}°</span><span class="level-pill ${zl.cls}">${zl.label}</span></span></div>
            <div class="rank-bar"><div style="width:${Math.max(3, rat * 100)}%;background:${zl.color}"></div></div></div>`;
        }).join('')}</div>`;
    }

    // Sessions list
    const list = document.getElementById('rep-session-list');
    if (!filtered.length) {
      list.innerHTML = '<p class="card-sub" style="padding:18px 0;text-align:center">선택한 기간에 저장된 세션이 없습니다.</p>';
    } else {
      list.innerHTML = [...filtered].reverse().map((s) => {
        const sc = sessionScore(s);
        const lv = scoreLevel(sc);
        return `<div class="session-row">
          <div class="session-left">
            <div class="sess-score ${lv.cls}">${sc}</div>
            <div><strong style="font-size:13px">세션 #${s.id} · ${s.mode}</strong>
              <div class="sess-meta">관측 ${formatDuration(s.observedMs)} · 넛지 ${s.nudgesShown}회 (복귀 ${s.nudgesRecovered})</div></div>
          </div>
          <button class="btn-mini" data-del="${s.id}" type="button">삭제</button>
        </div>`;
      }).join('');
      list.querySelectorAll('[data-del]').forEach((b) => {
        b.addEventListener('click', () => {
          this.sessions = this.sessions.filter((s) => s.id !== Number(b.dataset.del));
          this.saveSessions();
          this._renderReports();
        });
      });
    }
  }

  _exportCSV() {
    const rows = this._filteredSessions();
    if (!rows.length) return;
    const header = ['id', 'date', 'mode', 'observed_sec', 'score', 'nudges_shown', 'nudges_recovered'];
    const lines = [header.join(',')];
    rows.forEach((s) => {
      lines.push([s.id, new Date(s.startedUnix * 1000).toISOString(), `"${s.mode}"`, Math.round(s.observedMs / 1000), sessionScore(s), s.nudgesShown, s.nudgesRecovered].join(','));
    });
    const blob = new Blob(['\uFEFF' + lines.join('\n')], { type: 'text/csv;charset=utf-8' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = `axis-posture-report-${dateKey(new Date())}.csv`;
    a.click();
    URL.revokeObjectURL(a.href);
  }

  // ==================== SETTINGS (STUDIO MONITOR + iOS-26 SLIDERS) ====================
  _bindSettings() {
    document.getElementById('settings-tab-seg').querySelectorAll('.seg-opt').forEach((b) => {
      b.addEventListener('click', () => {
        const tab = Number(b.dataset.stab);
        b.parentElement.querySelectorAll('.seg-opt').forEach((x) => x.classList.remove('is-active'));
        b.classList.add('is-active');
        document.getElementById('settings-tab-0').classList.toggle('is-hidden', tab !== 0);
        document.getElementById('settings-tab-1').classList.toggle('is-hidden', tab !== 1);
      });
    });

    document.querySelectorAll('#set-monitor .corner-slot').forEach((btn) => {
      btn.addEventListener('click', () => {
        this.settings.corner = Number(btn.dataset.corner);
        this.saveSettings();
        this._syncSettingsUI();
      });
    });

    document.getElementById('set-nudge-mode-seg').querySelectorAll('.seg-opt').forEach((btn) => {
      btn.addEventListener('click', () => {
        this.settings.nudgeMode = Number(btn.dataset.mode);
        this.saveSettings();
        this._syncSettingsUI();
      });
    });

    document.getElementById('set-test-nudge-btn').addEventListener('click', () => this.showNudge(true));
    document.getElementById('set-open-wizard-btn').addEventListener('click', () => {
      document.getElementById('guide-modal').classList.remove('is-hidden');
    });

    // Authentic iOS 26 Discrete Sliders (solid at rest -> magnifying Liquid Glass ONLY while moving, smooth snap from release!)
    this._setupLiquidSlider('power-slider', 4, () => this.settings.speedStop, (v) => {
      this.settings.speedStop = v;
      this.saveSettings();
      this._syncSettingsUI();
    });
    this._setupLiquidSlider('sens-slider', 3, () => this.settings.sensStop, (v) => {
      this.settings.sensStop = v;
      const mult = [1.65, 1.0, 0.75][v] ?? 1.0;
      this.settings.limits = DEFAULT_LIMITS.map((d) => Math.round(d * mult * 2) / 2);
      this.saveSettings();
      this._syncSettingsUI();
    });

    document.getElementById('tog-bg-notify').addEventListener('change', (e) => {
      this.settings.bgNotify = e.target.checked;
      if (e.target.checked && 'Notification' in window && Notification.permission === 'default') {
        Notification.requestPermission();
      }
      this.saveSettings();
    });
    document.getElementById('tog-outline').addEventListener('change', (e) => {
      this.settings.showOutline = e.target.checked;
      this.saveSettings();
    });
    document.getElementById('tog-mirror').addEventListener('change', (e) => {
      this.settings.mirror = e.target.checked;
      this.saveSettings();
      this._syncSettingsUI();
    });
    document.getElementById('tog-save').addEventListener('change', (e) => {
      this.settings.saveSessions = e.target.checked;
      this.saveSettings();
    });
    document.getElementById('tog-dark').addEventListener('change', (e) => {
      const r = document.getElementById('set-dark-toggle-row').getBoundingClientRect();
      this.applyTheme(e.target.checked, true, { x: r.right - 38, y: r.top + r.height / 2 });
    });
    document.getElementById('adv-reset-btn').addEventListener('click', () => {
      this.settings.limits = [...DEFAULT_LIMITS];
      this.settings.enabled = [true, true, true, true, true, true, true];
      this.settings.sensStop = 1;
      this.saveSettings();
      this._syncSettingsUI();
    });
    document.getElementById('adv-download-win-btn').addEventListener('click', () => {
      document.getElementById('install-modal').classList.remove('is-hidden');
    });
    document.getElementById('adv-replay-guide-btn').addEventListener('click', () => {
      document.getElementById('guide-modal').classList.remove('is-hidden');
    });
    document.getElementById('adv-replay-intro-btn').addEventListener('click', () => this.replaySplash());
  }

  _setupLiquidSlider(id, stops, getVal, setVal) {
    const root = document.getElementById(id);
    const track = root.querySelector('.sl-track');
    const fill = root.querySelector('.sl-fill');
    const thumb = root.querySelector('.sl-thumb');
    const dots = [...root.querySelectorAll('.sl-dot')];
    const labels = [...root.querySelectorAll('.sl-labels button')];
    let dragging = false;
    let settleTimer = 0;

    const paint = (u, activeIdx, accent) => {
      const pct = `${u * 100}%`;
      fill.style.width = pct;
      thumb.style.left = pct;
      if (accent) {
        fill.style.background = accent;
      }
      dots.forEach((d, i) => {
        const passed = i / (stops - 1) <= u + 0.01;
        d.classList.toggle('is-passed', passed);
        d.style.background = passed && accent ? accent : '';
      });
      labels.forEach((l, i) => {
        l.classList.toggle('is-active', i === activeIdx);
        l.style.color = i === activeIdx && accent ? accent : '';
      });
    };

    root._paintSlider = (idx, accent) => {
      if (!dragging) paint(idx / (stops - 1), idx, accent);
    };

    const uFromClientX = (cx) => {
      const r = track.getBoundingClientRect();
      return Math.max(0, Math.min(1, (cx - r.left) / Math.max(1, r.width)));
    };

    const pulseMoving = () => {
      clearTimeout(settleTimer);
      root.classList.add('is-moving');
      settleTimer = setTimeout(() => {
        if (!dragging) root.classList.remove('is-moving');
      }, 240);
    };

    track.addEventListener('pointerdown', (e) => {
      dragging = true;
      root.classList.add('is-dragging', 'is-moving');
      track.setPointerCapture(e.pointerId);
      const u = uFromClientX(e.clientX);
      const idx = Math.round(u * (stops - 1));
      paint(u, idx, root.dataset.accent);
      if (idx !== getVal()) setVal(idx);
    });
    track.addEventListener('pointermove', (e) => {
      if (!dragging) return;
      const u = uFromClientX(e.clientX);
      const idx = Math.round(u * (stops - 1));
      paint(u, idx, root.dataset.accent);
      if (idx !== getVal()) setVal(idx);
    });
    const endDrag = (e) => {
      if (!dragging) return;
      dragging = false;
      root.classList.remove('is-dragging');
      const u = uFromClientX(e.clientX);
      const idx = Math.round(u * (stops - 1));
      setVal(idx);
      // Smooth glide straight from release point to nearest stop!
      requestAnimationFrame(() => paint(idx / (stops - 1), idx, root.dataset.accent));
      pulseMoving();
    };
    track.addEventListener('pointerup', endDrag);
    track.addEventListener('pointercancel', endDrag);

    labels.forEach((btn, i) => {
      btn.addEventListener('click', () => {
        pulseMoving();
        setVal(i);
      });
    });
  }

  _syncSettingsUI() {
    const s = this.settings;
    document.getElementById('set-corner-badge').textContent = `선택: ${CORNER_LABELS[s.corner]}`;
    document.querySelectorAll('#set-monitor .corner-slot').forEach((btn) => {
      const code = Number(btn.dataset.corner);
      const sel = code === s.corner;
      btn.classList.toggle('is-selected', sel);
      if (sel) {
        const lbl = code === 2 ? '오른쪽 위 · 추천' : CORNER_LABELS[code];
        btn.innerHTML = `<span class="slot-title"><span class="dot dot-teal"></span>${lbl}</span><span class="slot-mini-bar"><span></span></span>`;
      } else {
        btn.innerHTML = `<span>${CORNER_LABELS[code]}</span>`;
      }
    });

    document.getElementById('set-nudge-mode-seg').querySelectorAll('.seg-opt').forEach((b) => {
      b.classList.toggle('is-active', Number(b.dataset.mode) === s.nudgeMode);
    });
    const modeDescs = [
      '작업 흐름을 끊지 않고 선택한 모서리에 3D 모델과 복귀 화살표를 띄워요.',
      '3D 모델 없이 짧은 한 줄 안내 배너로 조용히 알려 드려요.',
      '화면 팝업 없이 실시간 측정과 리포트 기록만 조용히 유지합니다.',
    ];
    document.getElementById('set-nudge-desc').textContent = modeDescs[s.nudgeMode];
    const testBtn = document.getElementById('set-test-nudge-btn');
    testBtn.disabled = s.nudgeMode === 2;
    testBtn.textContent =
      s.nudgeMode === 1 ? '간단 텍스트 알림 지금 띄워보기' :
      s.nudgeMode === 2 ? '알림이 꺼져 있어요 (방식을 선택하세요)' : '3D 넛지 선택한 모서리에 띄워보기';

    const powMeta = [
      ['배터리 절약', 'badge-teal', 'var(--teal)', 'CPU와 배터리 부담을 최소로 줄여 조용히 작동해요'],
      ['스마트 자동 · 추천', 'badge-blue', 'var(--blue)', '안정 시 절전하고 움직일 때만 정밀하게 전환해요'],
      ['균형 표준', 'badge-teal', 'var(--teal)', '일상 작업에 알맞은 속도로 매끄럽게 측정해요'],
      ['부드럽게', 'badge-indigo', 'var(--indigo)', '발표·데모처럼 3D 움직임을 최고 수준으로 보여줘요'],
    ][s.speedStop];
    const pb = document.getElementById('pow-badge');
    pb.textContent = powMeta[0]; pb.className = `badge-chip ${powMeta[1]}`;
    document.getElementById('pow-desc').textContent = powMeta[3];
    const psl = document.getElementById('power-slider');
    psl.dataset.accent = powMeta[2];
    psl._paintSlider?.(s.speedStop, powMeta[2]);

    const sensMeta = [
      ['여유롭게', 'badge-teal', 'var(--teal)', '많이 구부정할 때만 느긋하게 알려 드려요'],
      ['보통 · 추천', 'badge-blue', 'var(--blue)', '일상 작업에 가장 자연스럽고 균형 잡힌 기준이에요'],
      ['꼼꼼하게', 'badge-warm', 'var(--warm)', '조금만 흐트러져도 빠르게 바로잡아 줘요'],
    ][s.sensStop];
    const sb = document.getElementById('sens-badge');
    sb.textContent = sensMeta[0]; sb.className = `badge-chip ${sensMeta[1]}`;
    document.getElementById('sens-desc').textContent = sensMeta[3];
    const ssl = document.getElementById('sens-slider');
    ssl.dataset.accent = sensMeta[2];
    ssl._paintSlider?.(s.sensStop, sensMeta[2]);

    document.getElementById('tog-bg-notify').checked = s.bgNotify;
    document.getElementById('tog-outline').checked = s.showOutline;
    document.getElementById('tog-mirror').checked = s.mirror;
    document.getElementById('tog-save').checked = s.saveSessions;
    document.getElementById('tog-dark').checked = s.dark;
    const hmBtn = document.getElementById('home-mirror-btn');
    hmBtn.classList.toggle('is-active', s.mirror);
    hmBtn.textContent = s.mirror ? '좌우 반전 켜짐' : '좌우 반전';

    // Advanced limit rows
    const advList = document.getElementById('adv-limits-list');
    advList.innerHTML = AXIS_NAMES.map((name, i) => `
      <div class="adv-row">
        <label class="toggle-row" style="padding:0;background:none">
          <input type="checkbox" data-adv-en="${i}" ${s.enabled[i] ? 'checked' : ''} />
          <span class="apple-switch" style="transform:scale(0.8)"></span>
        </label>
        <strong style="font-size:13px">${name}</strong>
        <input type="range" min="3" max="35" step="0.5" value="${s.limits[i]}" data-adv-val="${i}" ${s.enabled[i] ? '' : 'disabled'} />
        <span class="adv-deg">${s.limits[i].toFixed(1)}°</span>
        <span class="adv-rec">복귀 ${(s.limits[i] * 0.6).toFixed(1)}°</span>
      </div>`).join('');
    advList.querySelectorAll('[data-adv-en]').forEach((cb) => {
      cb.addEventListener('change', () => {
        s.enabled[Number(cb.dataset.advEn)] = cb.checked;
        this.saveSettings();
        this._syncSettingsUI();
      });
    });
    advList.querySelectorAll('[data-adv-val]').forEach((rng) => {
      rng.addEventListener('input', () => {
        const i = Number(rng.dataset.advVal);
        s.limits[i] = Number(rng.value);
        rng.nextElementSibling.textContent = `${s.limits[i].toFixed(1)}°`;
        rng.nextElementSibling.nextElementSibling.textContent = `복귀 ${(s.limits[i] * 0.6).toFixed(1)}°`;
        this.saveSettings();
      });
    });
  }

  // ==================== EXAMPLES VIEW ====================
  _bindExamples() {
    window.addEventListener('keydown', (e) => {
      if (this.activeNav !== 'examples') return;
      if (e.key === 'ArrowRight') { this.exIndex = (this.exIndex + 1) % 9; this._renderExamplesStrip(); this._renderExampleMetrics(); }
      if (e.key === 'ArrowLeft') { this.exIndex = (this.exIndex + 8) % 9; this._renderExamplesStrip(); this._renderExampleMetrics(); }
    });
    document.getElementById('ex-compare-btn').addEventListener('click', () => {
      this.exIndex = this.exIndex === 1 ? 2 : 1;
      this._renderExamplesStrip();
      this._renderExampleMetrics();
    });
  }

  _renderExamplesStrip() {
    const strip = document.getElementById('ex-picker-strip');
    strip.innerHTML = EXAMPLE_LABELS.map((lbl, i) => `
      <button class="ex-card ${i === this.exIndex ? 'is-active' : ''}" data-ex="${i}" type="button">
        <span style="font-size:11px;opacity:0.7">0${i + 1}</span>
        <span>${lbl}</span>
      </button>`).join('');
    strip.querySelectorAll('[data-ex]').forEach((b) => {
      b.addEventListener('click', () => {
        this.exIndex = Number(b.dataset.ex);
        this._renderExamplesStrip();
        this._renderExampleMetrics();
      });
    });
    document.getElementById('ex-title').textContent = EXAMPLE_LABELS[this.exIndex];
    document.getElementById('ex-meta').textContent = `자세 체험 0${this.exIndex + 1} / 09`;
  }

  _renderExampleMetrics() {
    const pose = this.examples[this.exIndex] || uprightPose();
    const neck = pose.neckDeg ?? 0;
    const trunk = pose.trunkDeg ?? 0;
    const score = pose.neck ? Math.round(Math.max(30, Math.min(100, 100 - (neck * 1.9 + trunk * 1.4)))) : null;
    const lv = scoreLevel(score);
    document.getElementById('ex-metrics-box').innerHTML = `
      <div class="verdict-hero">
        <div class="score-ring-wrap">
          <svg class="score-ring-svg" viewBox="0 0 92 92" width="88" height="88">
            <circle class="ring-bg" cx="46" cy="46" r="39" />
            <circle class="ring-arc" cx="46" cy="46" r="39" stroke-dasharray="245.04" stroke-dashoffset="${245.04 * (1 - (score ?? 0) / 100)}" style="stroke:${lv.color}" />
          </svg>
          <div class="score-ring-center"><span class="score-num">${score ?? '—'}</span><span class="score-sub">균형</span></div>
        </div>
        <div>
          <div class="verdict-top-row"><span class="level-pill ${lv.cls}">${lv.label}</span><span class="txt-mute">자세 예시</span></div>
          <h2 class="verdict-headline">${EXAMPLE_LABELS[this.exIndex]}</h2>
          <p class="verdict-advice">3D 모델을 드래그해 파란 수직 기준 윤곽과 현재 자세의 차이를 확인해 보세요.</p>
        </div>
      </div>
      <div class="panel-divider"></div>
      <div class="details-card" style="margin-top:0">
        <div class="detail-row"><span>어깨–귀 기울기</span><strong>${pose.neckDeg !== null ? pose.neckDeg.toFixed(1) + '°' : '—'}</strong></div>
        <div class="detail-row"><span>골반–어깨 기울기</span><strong>${pose.trunkDeg !== null ? pose.trunkDeg.toFixed(1) + '°' : '—'}</strong></div>
        <div class="detail-row"><span>목 지레팔 (d/L)</span><strong>${pose.neckDeg !== null ? Math.sin(pose.neckDeg * Math.PI / 180).toFixed(2) : '—'}</strong></div>
      </div>
      <button id="ex-nudge-demo-btn" class="btn-primary full-w" style="margin-top:16px" type="button">이 자세로 3D 넛지 미리보기</button>`;
    document.getElementById('ex-nudge-demo-btn').addEventListener('click', () => this.showNudge(true));
  }

  // ==================== 3D NUDGE / SIMPLE NUDGE POPUP ====================
  _bindNudgePopup() {
    document.getElementById('nudge-close-btn').addEventListener('click', () => this.hideNudge());
    document.getElementById('nudge-simple-close').addEventListener('click', () => this.hideNudge());
    document.getElementById('nudge-snooze-btn').addEventListener('click', () => {
      this.snoozeUntil = Date.now() + 10 * 60 * 1000;
      this.hideNudge();
    });
  }

  showNudge(isPreview = false) {
    if (this.settings.nudgeMode === 2) return;
    const pop = document.getElementById('nudge-popup');
    pop.classList.remove('corner-tr', 'corner-tl', 'corner-br', 'corner-bl', 'is-hidden');
    pop.classList.add(CORNER_CLASSES[this.settings.corner] || 'corner-tr');

    const simple = this.settings.nudgeMode === 1;
    document.getElementById('nudge-3d-body').classList.toggle('is-hidden', simple);
    document.getElementById('nudge-simple-body').classList.toggle('is-hidden', !simple);
    this.nudgeOpen = true;

    if (!isPreview && this.settings.bgNotify && document.hidden && 'Notification' in window && Notification.permission === 'granted') {
      new Notification('엑시스 · 자세 알림', { body: '머리가 앞으로 기울었어요. 턱을 가볍게 당겨 바른 자세로 돌아오세요.' });
    }
    clearTimeout(this._nudgePreviewTimer);
    if (isPreview) {
      this._nudgePreviewTimer = setTimeout(() => this.hideNudge(), 7000);
    }
  }

  hideNudge() {
    this.nudgeOpen = false;
    document.getElementById('nudge-popup').classList.add('is-hidden');
  }

  // ==================== MODALS (INSTALL & GUIDE) ====================
  _bindModals() {
    const installModal = document.getElementById('install-modal');
    const guideModal = document.getElementById('guide-modal');
    document.getElementById('install-app-btn').addEventListener('click', () => installModal.classList.remove('is-hidden'));
    document.getElementById('install-modal-close').addEventListener('click', () => installModal.classList.add('is-hidden'));
    installModal.addEventListener('click', (e) => { if (e.target === installModal) installModal.classList.add('is-hidden'); });

    document.getElementById('guide-open-btn').addEventListener('click', () => guideModal.classList.remove('is-hidden'));
    document.getElementById('guide-modal-close').addEventListener('click', () => guideModal.classList.add('is-hidden'));
    document.getElementById('guide-start-btn').addEventListener('click', () => guideModal.classList.add('is-hidden'));
    document.getElementById('guide-replay-intro-btn').addEventListener('click', () => {
      guideModal.classList.add('is-hidden');
      this.replaySplash();
    });
    guideModal.addEventListener('click', (e) => { if (e.target === guideModal) guideModal.classList.add('is-hidden'); });
  }
}

new AxisWebApp().init();
