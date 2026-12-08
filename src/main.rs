use axum::{response::Html, routing::get, Router};
use local_ip_address::local_ip;
use std::net::SocketAddr;

#[tokio::main]
async fn main() {
    let app = Router::new().route("/", get(index_handler));

    let addr = SocketAddr::from(([0, 0, 0, 0], 8080));
    let ip_display = match local_ip() {
        Ok(ip) => ip.to_string(),
        Err(_) => "localhost".to_string(),
    };

    println!("HTTP Camera Web Server running at http://{}:8080", ip_display);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn index_handler() -> Html<&'static str> {
    Html(r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>WebRTC Camera to MediaMTX</title>
  <style>
    body { font-family: system-ui, sans-serif; background: #111; color: #fff; text-align: center; padding: 1rem; }
    video { width: 100%; max-width: 480px; border-radius: 8px; background: #000; margin: 1rem 0; }
    input, button { padding: 0.7rem 1rem; font-size: 1rem; border-radius: 6px; border: none; margin: 0.3rem; }
    input { width: 80%; max-width: 380px; }
    button { background: #2563eb; color: white; cursor: pointer; }
    button.stop { background: #dc2626; }
    #status { margin-top: 0.8rem; color: #a3e635; font-size: 0.9rem; }
  </style>
</head>
<body>
  <h2>Camera → MediaMTX (WHIP)</h2>
  <video id="preview" autoplay playsinline muted></video><br />
  <input id="whipUrl" type="text" value="http://192.168.1" placeholder="MediaMTX WHIP URL" /><br />
  <button id="startBtn" onclick="startStream()">Start Streaming</button>
  <button id="stopBtn" class="stop" onclick="stopStream()" disabled>Stop</button>
  <div id="status">Idle</div>

  <script>
    let pc = null;
    let localStream = null;
    let whipResourceUrl = null;

    async function startStream() {
      const whipUrl = document.getElementById('whipUrl').value.trim();
      const status = document.getElementById('status');
      try {
        status.textContent = "Requesting camera...";
        localStream = await navigator.mediaDevices.getUserMedia({
          video: { facingMode: "environment", width: { ideal: 1280 }, height: { ideal: 720 } },
          audio: true
        });
        document.getElementById('preview').srcObject = localStream;

        pc = new RTCPeerConnection();
        localStream.getTracks().forEach(track => pc.addTrack(track, localStream));

        const offer = await pc.createOffer();
        await pc.setLocalDescription(offer);

        // Wait for ICE gathering to finish so candidates are included in the SDP
        await new Promise(resolve => {
          if (pc.iceGatheringState === 'complete') resolve();
          else pc.onicegatheringstatechange = () => {
            if (pc.iceGatheringState === 'complete') resolve();
          };
        });

        status.textContent = "Connecting to MediaMTX...";
        const res = await fetch(whipUrl, {
          method: "POST",
          headers: { "Content-Type": "application/sdp" },
          body: pc.localDescription.sdp
        });

        if (!res.ok) throw new Error(`HTTP ${res.status}: ${await res.text()}`);

        whipResourceUrl = res.headers.get("Location");
        const answerSdp = await res.text();
        await pc.setRemoteDescription({ type: "answer", sdp: answerSdp });

        status.textContent = "Live! Streaming to MediaMTX.";
        document.getElementById('startBtn').disabled = true;
        document.getElementById('stopBtn').disabled = false;
      } catch (err) {
        status.textContent = "Error: " + err.message;
        console.error(err);
      }
    }

    async function stopStream() {
      if (whipResourceUrl) {
        await fetch(whipResourceUrl, { method: "DELETE" }).catch(() => {});
        whipResourceUrl = null;
      }
      if (pc) { pc.close(); pc = null; }
      if (localStream) { localStream.getTracks().forEach(t => t.stop()); localStream = null; }
      document.getElementById('preview').srcObject = null;
      document.getElementById('status').textContent = "Stopped";
      document.getElementById('startBtn').disabled = false;
      document.getElementById('stopBtn').disabled = true;
    }
  </script>
</body>
</html>"#)
}
