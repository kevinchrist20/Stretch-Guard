#!/usr/bin/env python3
"""
Stretch Guard — Pose Detection Sidecar

Communicates with the Tauri app over stdin/stdout using JSON lines.
Uses MediaPipe Pose to detect whether the user is sitting, standing, or moving.

Protocol:
  Input  (stdin):  {"command": "start"} | {"command": "stop"} | {"command": "status"}
  Output (stdout): {"status": "sitting"|"standing"|"moving", "confidence": 0.0-1.0}
"""

import sys
import json
import time
import signal
import threading

# Graceful shutdown
running = True

def signal_handler(sig, frame):
    global running
    running = False

signal.signal(signal.SIGINT, signal_handler)
signal.signal(signal.SIGTERM, signal_handler)


def send_response(data: dict):
    """Send a JSON response to the Tauri app via stdout."""
    print(json.dumps(data), flush=True)


def detect_pose_loop():
    """
    Main pose detection loop using MediaPipe.
    Falls back to a simple 'sitting' status if dependencies aren't available.
    """
    try:
        import cv2
        import mediapipe as mp

        mp_pose = mp.solutions.pose
        pose = mp_pose.Pose(
            static_image_mode=False,
            model_complexity=0,  # Fastest model
            min_detection_confidence=0.5,
            min_tracking_confidence=0.5,
        )
        cap = cv2.VideoCapture(0)

        if not cap.isOpened():
            send_response({"error": "camera_unavailable", "message": "Cannot open camera"})
            return

        send_response({"event": "camera_started"})

        prev_hip_y = None
        movement_threshold = 0.03  # Normalized coordinate change threshold

        while running:
            ret, frame = cap.read()
            if not ret:
                time.sleep(0.1)
                continue

            # Convert to RGB for MediaPipe
            rgb_frame = cv2.cvtColor(frame, cv2.COLOR_BGR2RGB)
            results = pose.process(rgb_frame)

            if results.pose_landmarks:
                landmarks = results.pose_landmarks.landmark

                # Key landmarks for posture detection
                nose = landmarks[mp_pose.PoseLandmark.NOSE]
                left_shoulder = landmarks[mp_pose.PoseLandmark.LEFT_SHOULDER]
                right_shoulder = landmarks[mp_pose.PoseLandmark.RIGHT_SHOULDER]
                left_hip = landmarks[mp_pose.PoseLandmark.LEFT_HIP]
                right_hip = landmarks[mp_pose.PoseLandmark.RIGHT_HIP]
                left_knee = landmarks[mp_pose.PoseLandmark.LEFT_KNEE]
                right_knee = landmarks[mp_pose.PoseLandmark.RIGHT_KNEE]

                # Average hip and shoulder positions
                avg_hip_y = (left_hip.y + right_hip.y) / 2
                avg_shoulder_y = (left_shoulder.y + right_shoulder.y) / 2
                avg_knee_y = (left_knee.y + right_knee.y) / 2

                # Determine posture
                # Standing: hips are higher in frame (lower y value), knees visible below
                # Sitting: hips and knees at similar y levels
                hip_knee_diff = avg_knee_y - avg_hip_y
                torso_length = avg_hip_y - avg_shoulder_y

                # Detect movement
                is_moving = False
                if prev_hip_y is not None:
                    movement = abs(avg_hip_y - prev_hip_y)
                    is_moving = movement > movement_threshold
                prev_hip_y = avg_hip_y

                if is_moving:
                    status = "moving"
                    confidence = min(1.0, abs(avg_hip_y - (prev_hip_y or avg_hip_y)) / movement_threshold)
                elif hip_knee_diff > 0.15 and torso_length > 0.1:
                    status = "standing"
                    confidence = min(1.0, hip_knee_diff / 0.3)
                else:
                    status = "sitting"
                    confidence = 0.8

                send_response({
                    "status": status,
                    "confidence": round(confidence, 2),
                })
            else:
                send_response({
                    "status": "unknown",
                    "confidence": 0.0,
                    "message": "No person detected in frame",
                })

            # Process at ~2 FPS to save CPU
            time.sleep(0.5)

        cap.release()
        pose.close()

    except ImportError as e:
        send_response({
            "error": "missing_dependency",
            "message": f"Install dependencies: pip install opencv-python mediapipe. Missing: {e}",
        })
    except Exception as e:
        send_response({
            "error": "detection_error",
            "message": str(e),
        })


def main():
    """Main loop: read commands from stdin, respond on stdout."""
    send_response({"event": "ready"})

    detection_thread = None

    for line in sys.stdin:
        if not running:
            break

        line = line.strip()
        if not line:
            continue

        try:
            cmd = json.loads(line)
        except json.JSONDecodeError:
            send_response({"error": "invalid_json", "raw": line})
            continue

        command = cmd.get("command", "")

        if command == "start":
            if detection_thread is None or not detection_thread.is_alive():
                detection_thread = threading.Thread(target=detect_pose_loop, daemon=True)
                detection_thread.start()
                send_response({"event": "detection_started"})
            else:
                send_response({"event": "already_running"})

        elif command == "stop":
            global running
            running = False
            send_response({"event": "detection_stopped"})

        elif command == "status":
            is_running = detection_thread is not None and detection_thread.is_alive()
            send_response({"event": "status", "detecting": is_running})

        elif command == "ping":
            send_response({"event": "pong"})

        else:
            send_response({"error": "unknown_command", "command": command})

    send_response({"event": "shutdown"})


if __name__ == "__main__":
    main()
