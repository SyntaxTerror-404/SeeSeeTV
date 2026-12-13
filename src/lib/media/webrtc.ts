import { streamStart, streamStop } from '../ipc/stream';

function waitForIceGathering(pc: RTCPeerConnection, timeoutMs = 400): Promise<void> {
  if (pc.iceGatheringState === 'complete') {
    return Promise.resolve();
  }
  return new Promise((resolve) => {
    let settled = false;
    const finish = () => {
      if (settled) return;
      settled = true;
      pc.removeEventListener('icegatheringstatechange', onStateChange);
      clearTimeout(timer);
      resolve();
    };
    const onStateChange = () => {
      if (pc.iceGatheringState === 'complete') {
        finish();
      }
    };
    const timer = setTimeout(finish, timeoutMs);
    pc.addEventListener('icegatheringstatechange', onStateChange);
  });
}

interface SharedPeerEntry {
  pc: RTCPeerConnection;
  stream: MediaStream | null;
  consumers: Set<HTMLVideoElement>;
  closed: boolean;
}

const activePeers = new Map<string, SharedPeerEntry>();

function attachStream(videoEl: HTMLVideoElement, stream: MediaStream) {
  if (videoEl.srcObject !== stream) {
    videoEl.srcObject = stream;
    void videoEl.play().catch(() => {});
  }
}

async function connectSharedPeer(
  cameraId: string,
  entry: SharedPeerEntry,
  profileToken: string | null,
  onError: (err: unknown) => void
) {
  try {
    entry.pc.ontrack = (ev) => {
      if (entry.closed) return;
      const stream = ev.streams[0] ?? new MediaStream([ev.track]);
      entry.stream = stream;
      for (const el of entry.consumers) {
        attachStream(el, stream);
      }
    };

    entry.pc.addTransceiver('video', { direction: 'recvonly' });

    const offer = await entry.pc.createOffer();
    if (entry.closed) return;

    await entry.pc.setLocalDescription(offer);
    await waitForIceGathering(entry.pc, 400);
    if (entry.closed) return;

    const localSdp = entry.pc.localDescription?.sdp ?? offer.sdp;
    if (!localSdp) {
      throw new Error('Failed to generate WebRTC SDP offer');
    }

    const answer = await streamStart(cameraId, profileToken, localSdp);
    if (entry.closed) {
      void streamStop(cameraId).catch(() => {});
      return;
    }

    await entry.pc.setRemoteDescription({
      type: 'answer',
      sdp: answer.sdpAnswer
    });
  } catch (err) {
    if (!entry.closed) {
      onError(err);
    }
  }
}

export function acquireWebRtcStream(
  cameraId: string,
  profileToken: string | null,
  videoEl: HTMLVideoElement,
  onError: (err: unknown) => void,
  forceRestart = false
): () => void {
  if (forceRestart) {
    const prev = activePeers.get(cameraId);
    if (prev) {
      prev.closed = true;
      prev.pc.ontrack = null;
      prev.pc.close();
      activePeers.delete(cameraId);
      void streamStop(cameraId).catch(() => {});
    }
  }

  let entry = activePeers.get(cameraId);
  if (!entry) {
    entry = {
      pc: new RTCPeerConnection({ iceServers: [] }),
      stream: null,
      consumers: new Set([videoEl]),
      closed: false
    };
    activePeers.set(cameraId, entry);
    void connectSharedPeer(cameraId, entry, profileToken, onError);
  } else {
    entry.consumers.add(videoEl);
    if (entry.stream) {
      attachStream(videoEl, entry.stream);
    }
  }

  let released = false;
  return () => {
    if (released) return;
    released = true;
    videoEl.srcObject = null;

    const current = activePeers.get(cameraId);
    if (!current || current !== entry) return;

    current.consumers.delete(videoEl);
    if (current.consumers.size === 0) {
      current.closed = true;
      current.pc.ontrack = null;
      current.pc.close();
      activePeers.delete(cameraId);
      void streamStop(cameraId).catch(() => {});
    }
  };
}
