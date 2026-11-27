import { onMounted, onUnmounted, ref } from "vue";
import { FilesetResolver, PoseLandmarker } from "@mediapipe/tasks-vision";

// MediaPipe pose landmark indices — stable across model versions.
const NOSE = 0; // eslint-disable-line no-unused-vars
const LEFT_SHOULDER = 11;
const RIGHT_SHOULDER = 12;
const LEFT_HIP = 23;
const RIGHT_HIP = 24;
const LEFT_KNEE = 25;
const RIGHT_KNEE = 26;

const MOVEMENT_THRESHOLD = 0.03; // normalized hip-y change between samples
const DETECT_INTERVAL_MS = 500; // ~2 FPS, same budget as the old Python sidecar

// The WASM runtime + model take 1-2s to initialize, so the landmarker
// is cached for the app's lifetime and reused for every break.
let landmarkerPromise = null;

function loadLandmarker() {
  if (!landmarkerPromise) {
    landmarkerPromise = (async () => {
      const fileset = await FilesetResolver.forVisionTasks("/mediapipe/wasm");
      const create = (delegate) =>
        PoseLandmarker.createFromOptions(fileset, {
          baseOptions: {
            modelAssetPath: "/mediapipe/pose_landmarker_lite.task",
            delegate,
          },
          runningMode: "VIDEO",
          numPoses: 1,
        });
      // GPU (WebGL) is much cheaper; fall back to CPU if unavailable.
      try {
        return await create("GPU");
      } catch {
        return await create("CPU");
      }
    })();
    landmarkerPromise.catch(() => {
      landmarkerPromise = null; // allow a retry on the next break
    });
  }
  return landmarkerPromise;
}

/**
 * Pose detection for one break session: sitting / standing / moving.
 *
 * Lifecycle is tied to the calling component — detection starts on
 * mount (if enabled) and the camera is released on unmount, so the
 * camera is only ever on while the break overlay is visible.
 *
 * Statuses: "" (idle) | "loading" | "unavailable" | "unknown"
 *           | "sitting" | "standing" | "moving"
 */
export function usePoseDetection(enabled) {
  const poseStatus = ref("");
  const cameraOn = ref(false);
  const videoRef = ref(null);

  let landmarker = null;
  let stream = null;
  let detectTimer = null;
  let lastVideoTime = -1;
  let prevHipY = null;

  function classify() {
    const video = videoRef.value;
    if (!video || video.readyState < 2 || video.currentTime === lastVideoTime) {
      return;
    }
    lastVideoTime = video.currentTime;

    const result = landmarker.detectForVideo(video, performance.now());
    const lm = result.landmarks?.[0];
    if (!lm) {
      poseStatus.value = "unknown";
      return;
    }

    const avgY = (a, b) => (lm[a].y + lm[b].y) / 2;
    const hipY = avgY(LEFT_HIP, RIGHT_HIP);
    const shoulderY = avgY(LEFT_SHOULDER, RIGHT_SHOULDER);
    const kneeY = avgY(LEFT_KNEE, RIGHT_KNEE);

    const hipKneeDiff = kneeY - hipY;
    const torsoLength = hipY - shoulderY;

    // Same heuristic the Python sidecar used: hips moving between
    // samples means movement; knees clearly below hips with a visible
    // torso means standing. At a desk the knees are usually out of
    // frame, which falls through to sitting.
    const isMoving =
      prevHipY !== null && Math.abs(hipY - prevHipY) > MOVEMENT_THRESHOLD;
    prevHipY = hipY;

    if (isMoving) {
      poseStatus.value = "moving";
    } else if (hipKneeDiff > 0.15 && torsoLength > 0.1) {
      poseStatus.value = "standing";
    } else {
      poseStatus.value = "sitting";
    }
  }

  async function start() {
    poseStatus.value = "loading";
    try {
      landmarker = await loadLandmarker();
      stream = await navigator.mediaDevices.getUserMedia({
        video: { width: 640, height: 480 },
      });

      const video = videoRef.value;
      video.srcObject = stream;
      await video.play();

      cameraOn.value = true;
      lastVideoTime = -1;
      prevHipY = null;
      detectTimer = setInterval(classify, DETECT_INTERVAL_MS);
    } catch (e) {
      console.error("Pose detection failed to start:", e);
      stop();
      // A macOS TCC denial (missing Info.plist key or "Don't Allow" in
      // System Settings) is its own status so the UI can point at the
      // fix — anything else is treated as the camera being unusable.
      poseStatus.value = e?.name === "NotAllowedError" ? "denied" : "unavailable";
    }
  }

  function stop() {
    if (detectTimer) clearInterval(detectTimer);
    detectTimer = null;
    if (stream) stream.getTracks().forEach((track) => track.stop());
    stream = null;
    if (videoRef.value) videoRef.value.srcObject = null;
    cameraOn.value = false;
    poseStatus.value = "";
  }

  onMounted(() => {
    if (enabled) start();
  });

  onUnmounted(stop);

  return { poseStatus, cameraOn, videoRef };
}
