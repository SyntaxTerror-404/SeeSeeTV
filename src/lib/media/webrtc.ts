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

export class WebRtcStreamClient {
  private pc: RTCPeerConnection | null = null;
  private closed = false;

  async connect(
    cameraId: string,
    profileToken: string | null,
    videoEl: HTMLVideoElement
  ): Promise<void> {
    const pc = new RTCPeerConnection({ iceServers: [] });
    this.pc = pc;

    pc.ontrack = (ev) => {
      if (this.closed) return;
      const stream = ev.streams[0] ?? new MediaStream([ev.track]);
      if (videoEl.srcObject !== stream) {
        videoEl.srcObject = stream;
        void videoEl.play().catch(() => {});
      }
    };

    pc.addTransceiver('video', { direction: 'recvonly' });

    const offer = await pc.createOffer();
    if (this.closed) return;

    await pc.setLocalDescription(offer);
    await waitForIceGathering(pc, 400);
    if (this.closed) return;

    const localSdp = pc.localDescription?.sdp ?? offer.sdp;
    if (!localSdp) {
      throw new Error('Failed to generate WebRTC SDP offer');
    }

    const answer = await streamStart(cameraId, profileToken, localSdp);
    if (this.closed) {
      void streamStop(cameraId).catch(() => {});
      return;
    }

    await pc.setRemoteDescription({
      type: 'answer',
      sdp: answer.sdpAnswer
    });
  }

  async disconnect(cameraId: string): Promise<void> {
    this.closed = true;
    if (this.pc) {
      this.pc.ontrack = null;
      this.pc.close();
      this.pc = null;
    }
    await streamStop(cameraId).catch(() => {});
  }
}
