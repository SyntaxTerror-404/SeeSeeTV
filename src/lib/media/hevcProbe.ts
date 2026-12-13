export interface HevcCapability {
  supported: boolean;
  webrtcCapable: boolean;
  decodingSupported: boolean;
  powerEfficient: boolean;
}

export async function probeHevcSupport(): Promise<HevcCapability> {
  let webrtcCapable = false;
  try {
    const caps =
      typeof RTCRtpReceiver !== 'undefined' && typeof RTCRtpReceiver.getCapabilities === 'function'
        ? RTCRtpReceiver.getCapabilities('video')
        : null;
    if (caps?.codecs) {
      webrtcCapable = caps.codecs.some((c) => {
        const mime = c.mimeType.toLowerCase();
        return mime === 'video/h265' || mime === 'video/hevc';
      });
    }
  } catch {
    webrtcCapable = false;
  }

  let decodingSupported = false;
  let powerEfficient = false;

  if (
    typeof navigator !== 'undefined' &&
    navigator.mediaCapabilities &&
    typeof navigator.mediaCapabilities.decodingInfo === 'function'
  ) {
    const candidates = [
      {
        type: 'webrtc' as const,
        video: {
          contentType: 'video/H265',
          width: 1920,
          height: 1080,
          bitrate: 4_000_000,
          framerate: 30
        }
      },
      {
        type: 'media-source' as const,
        video: {
          contentType: 'video/mp4; codecs="hvc1.1.6.L93.90"',
          width: 1920,
          height: 1080,
          bitrate: 4_000_000,
          framerate: 30
        }
      }
    ];

    for (const cfg of candidates) {
      try {
        const info = await navigator.mediaCapabilities.decodingInfo(cfg);
        if (info.supported) {
          decodingSupported = true;
          powerEfficient = info.powerEfficient;
          break;
        }
      } catch {
        // Try next contentType probe
      }
    }
  } else {
    decodingSupported = webrtcCapable;
  }

  return {
    supported: webrtcCapable && decodingSupported,
    webrtcCapable,
    decodingSupported,
    powerEfficient
  };
}
