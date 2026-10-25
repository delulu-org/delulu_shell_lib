import { invoke } from '@tauri-apps/api/core';
import type {
    BrowseFeed,
    DetailsPayload,
    EpisodeItem,
    HeroMeta,
    HomeFeed,
    MediaCard,
    SearchResult,
} from './types';

async function callPlugin<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
    try {
        return await invoke<T>(`plugin:delulu_shell|${cmd}`, args);
    } catch (err) {
        if (typeof err === 'string' && (err.includes('not found') || err.includes('plugin:delulu_shell'))) {
            return await invoke<T>(cmd, args);
        }
        throw err;
    }
}

export const engineApi = {
    getHomeFeed: (): Promise<HomeFeed> => callPlugin<HomeFeed>('get_home_feed'),

    getMoviesFeed: (page = 1, mood?: string): Promise<BrowseFeed> =>
        callPlugin<BrowseFeed>('get_movies_feed', { page, mood }),

    getTvFeed: (page = 1, mood?: string): Promise<BrowseFeed> =>
        callPlugin<BrowseFeed>('get_tv_feed', { page, mood }),

    getDetailsFeed: (mediaType: 'movie' | 'tv' | string, id: number): Promise<DetailsPayload> =>
        callPlugin<DetailsPayload>('get_details_feed', { mediaType, id }),

    getTvSeasonEpisodes: (tvId: number, seasonNumber: number): Promise<EpisodeItem[]> =>
        callPlugin<EpisodeItem[]>('get_tv_season_episodes', { tvId, seasonNumber }),

    getRandomFeed: (): Promise<MediaCard[]> => callPlugin<MediaCard[]>('get_random_feed'),

    getHeroMeta: (tmdbId: number, mediaType: 'movie' | 'tv' | string): Promise<HeroMeta> =>
        callPlugin<HeroMeta>('get_hero_meta', { tmdbId, mediaType }),

    getTrailerVideo: (id: number, mediaType: 'movie' | 'tv' | string): Promise<string | null> =>
        callPlugin<string | null>('get_trailer_video', { id, mediaType }),

    searchCatalog: (query: string): Promise<SearchResult> =>
        callPlugin<SearchResult>('search_catalog', { query }),

    clearDiskCache: (): Promise<void> => callPlugin<void>('clear_disk_cache'),
};
