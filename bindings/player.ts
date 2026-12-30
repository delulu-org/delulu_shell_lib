// ============================================================================
// Delulu Shell Lib - Player Client Bindings
// Generic domain-driven Player API interfacing with MPV / ExoPlayer / AVPlayer
// ============================================================================

import { callPlugin, listenEvent, type UnlistenFn } from './ipc';
import type {
    AudioDevice,
    PlayerConfig,
    PlaybackTimePayload,
    PlaybackStatePayload,
    VideoReadyPayload,
    PlaybackEndedPayload,
    StreamMetadataPayload,
} from './types';

export interface PresenceMedia {
    title: string;
    mediaType?: string;
    seasonNumber?: number | null;
    episodeNumber?: number | null;
    episodeName?: string | null;
    posterUrl?: string | null;
    releaseYear?: string | null;
}

export interface PresenceStatus {
    enabled: boolean;
    connected: boolean;
    hasMedia: boolean;
    playing: boolean;
    showing: boolean;
}

export const playerApi = {
    /** Attach native window handle */
    initWindow: (windowHandle: number): Promise<void> =>
        callPlugin<void>('player_init_window', { windowHandle }),

    /** Load media URL and start playback with optional resume position */
    load: (url: string, title: string, startTime?: number): Promise<void> =>
        callPlugin<void>('player_load', { url, title, startTime }),

    /** Resume playback */
    play: (): Promise<void> => callPlugin<void>('player_play'),

    /** Pause playback */
    pause: (): Promise<void> => callPlugin<void>('player_pause'),

    /** Toggle play / pause state */
    togglePause: (): Promise<void> => callPlugin<void>('player_toggle_pause'),

    /** Seek to absolute time position in seconds with optional keyframe/exact flag */
    seek: (seconds: number, exact: boolean = true): Promise<void> =>
        callPlugin<void>('player_seek', { seconds, exact }),

    /** Relative seek by seconds delta (e.g. +10, -10) */
    seekRelative: (delta: number): Promise<void> =>
        callPlugin<void>('player_seek_relative', { delta }),

    /** Set playback volume (0 - 100) */
    setVolume: (volume: number): Promise<void> => callPlugin<void>('player_set_volume', { volume }),

    /** Set video zoom level (0.0 = fit, +0.1 per step) */
    setZoom: (zoom: number): Promise<void> => callPlugin<void>('player_set_zoom', { zoom }),

    /** Apply client configuration (HW decoding, buffer, surround sound, RTX) */
    applyConfig: (config: PlayerConfig): Promise<void> =>
        callPlugin<void>('player_apply_config', { config }),

    /** Stop playback and reset video canvas */
    stop: (): Promise<void> => callPlugin<void>('player_stop'),

    /** Fetch current decoded stream metadata on demand */
    getMetadata: (): Promise<StreamMetadataPayload> =>
        callPlugin<StreamMetadataPayload>('player_get_metadata'),

    /** Get available audio output devices */
    getAudioDevices: (): Promise<AudioDevice[]> =>
        callPlugin<AudioDevice[]>('player_get_audio_devices'),

    /** Get current audio output device identifier */
    getCurrentAudioDevice: (): Promise<string> =>
        callPlugin<string>('player_get_current_audio_device'),

    /** Switch audio output device on the fly */
    setAudioDevice: (name: string): Promise<void> =>
        callPlugin<void>('player_set_audio_device', { name }),

    /** Toggle virtual curved display (IMAX parabolic warp) */
    toggleCurvedDisplay: (enabled: boolean): Promise<void> =>
        callPlugin<void>('player_toggle_curved_display', { enabled }),

    /** Set or remove active subtitle track URL */
    setSubtitle: (url: string | null): Promise<void> =>
        callPlugin<void>('player_set_subtitle', { url }),

    /** Set subtitle delay in seconds (negative = earlier, positive = later) */
    setSubtitleDelay: (delay: number): Promise<void> =>
        callPlugin<void>('player_set_subtitle_delay', { delay }),

    /** Set subtitle font scale factor (1.0 = 100%) */
    setSubtitleScale: (scale: number): Promise<void> =>
        callPlugin<void>('player_set_subtitle_scale', { scale }),

    /** Set subtitle vertical position / margin offset */
    setSubtitlePosition: (position: number): Promise<void> =>
        callPlugin<void>('player_set_subtitle_position', { position }),

    /** Apply subtitle appearance styling (text color, background box, outline, scale) */
    setSubtitleStyles: (options: {
        color?: string;
        bgColor?: string;
        outlineColor?: string;
        scale?: number;
    }): Promise<void> =>
        callPlugin<void>('player_set_subtitle_styles', {
            color: options.color,
            bgColor: options.bgColor,
            outlineColor: options.outlineColor,
            scale: options.scale,
        }),

    /** Select active audio track by track ID */
    setAudioTrack: (id: number): Promise<void> =>
        callPlugin<void>('player_set_audio_track', { id }),

    /** Select active video track by track ID (<= 0 restores auto) */
    setVideoTrack: (id: number): Promise<void> =>
        callPlugin<void>('player_set_video_track', { id }),

    /** Set playback speed multiplier (0.25x - 2.0x+) */
    setSpeed: (speed: number): Promise<void> =>
        callPlugin<void>('player_set_speed', { speed }),

    /** Set video rotation angle in degrees (0, 90, 180, 270) */
    setVideoRotate: (degrees: number): Promise<void> =>
        callPlugin<void>('player_set_video_rotate', { degrees }),

    /** Set video aspect ratio override ("-1" for Auto, "16:9", "4:3", "21:9", "2.35:1") */
    setAspectRatio: (ratio: string): Promise<void> =>
        callPlugin<void>('player_set_aspect_ratio', { ratio }),

    /** Enable or disable deinterlacing */
    setDeinterlace: (enabled: boolean): Promise<void> =>
        callPlugin<void>('player_set_deinterlace', { enabled }),

    /** Toggle dynamic audio loudness normalization filter */
    toggleAudioNormalization: (): Promise<boolean> =>
        callPlugin<boolean>('player_toggle_audio_normalization'),

    /** Take screenshot of current video frame */
    screenshot: (filepath?: string | null, includeSubtitles: boolean = true): Promise<void> =>
        callPlugin<void>('player_screenshot', {
            filepath: filepath ?? null,
            includeSubtitles,
        }),

    /** Set active media metadata for Discord Rich Presence during playback */
    setPresenceMedia: (media: PresenceMedia): Promise<void> =>
        callPlugin<void>('presence_set_media', { media }),

    /** Enable or disable Discord Rich Presence at runtime */
    setPresenceEnabled: (enabled: boolean): Promise<void> =>
        callPlugin<void>('presence_set_enabled', { enabled }),

    /** Fetch current Discord Rich Presence status */
    getPresenceStatus: (): Promise<PresenceStatus> =>
        callPlugin<PresenceStatus>('presence_get_status'),

    // ── Event Subscriptions ─────────────────────────────────────────────────

    /** Fired when decoded stream metadata (resolution, codecs, HDR, channels) changes */
    onMetadata: (callback: (payload: StreamMetadataPayload) => void): Promise<UnlistenFn> =>
        listenEvent<StreamMetadataPayload>('player:metadata', callback),

    /** Fired when the first video frame is painted to Direct3D, indicating it is safe to show video */
    onVideoReady: (callback: (payload: VideoReadyPayload) => void): Promise<UnlistenFn> =>
        listenEvent<VideoReadyPayload>('player:video-ready', callback),

    /** Real-time playback position and duration updates */
    onTime: (callback: (payload: PlaybackTimePayload) => void): Promise<UnlistenFn> =>
        listenEvent<PlaybackTimePayload>('player:time', callback),

    /** Real-time play/pause state, buffering state, and volume updates */
    onState: (callback: (payload: PlaybackStatePayload) => void): Promise<UnlistenFn> =>
        listenEvent<PlaybackStatePayload>('player:state', callback),

    /** Fired when playback ends */
    onEnded: (callback: (payload: PlaybackEndedPayload) => void): Promise<UnlistenFn> =>
        listenEvent<PlaybackEndedPayload>('player:ended', callback),
};
