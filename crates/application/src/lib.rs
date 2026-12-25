//! Casos de uso y puertos. No conoce ninguna implementación concreta.
#![forbid(unsafe_code)]

mod addons;
mod browse;
mod collections;
mod details;
mod extras;
mod home;
mod images;
mod intros;
mod library;
mod link;
mod metadata;
mod player;
mod profiles;
mod progress;
mod search;
mod settings;
mod storage;
mod streams;
mod torrents;

pub use addons::{
    ADDON_WARNING, AddonError, AddonFile, AddonLink, AddonSource, AddonStore, Imported,
    ManageAddons,
};
pub use browse::{
    AddonCatalog, AddonCatalogSource, AddonCatalogs, AddonPage, AddonTitle, BrowseCatalog, Catalog,
    CatalogEntry, CatalogPage, CatalogProvider, DiscoverCatalog, Genre, Home,
};
pub use collections::{
    Collection, CollectionError, CollectionId, CollectionStore, ManageCollections,
};
pub use details::{MetadataError, MetadataProvider};
pub use extras::{
    CastPhoto, CastPhotos, MAX_RELATED, Performer, PhotoCredit, Portrait, PortraitProvider,
    RelatedProvider, fold_name,
};
pub use home::{HomeCache, SavedHome};
pub use images::{IMAGE_CHOICES_MB, ImageCache, ImageSpace};
pub use intros::{Intro, IntroFinder};
pub use library::{LibraryError, LibraryList, LibraryStore, ManageLibrary, SavedTitle};
pub use link::{
    ConnectionMonitor, LinkProbe, MIN_SAMPLE_BYTES, SAMPLE_BYTES, SLOW_AT_OR_BELOW_MBPS,
    SpeedSample,
};
pub use metadata::{MetadataSource, MetadataStore};
pub use player::{
    AudioInfo, ExternalSubtitle, FALLBACK_ORIGIN, MediaSource, PlaybackInfo, PlaybackState, Player,
    PlayerError, PreferredAudio, Track, VideoFrame, VideoStats, preferred_audio,
    preferred_subtitle,
};
pub use profiles::{MAX_PROFILES, ManageProfiles, ProfileError, ProfileStore};
pub use progress::{ManageProgress, ProgressEntry, ProgressError, ProgressStore};
pub use search::{
    SearchError, SearchFilter, SearchProvider, SearchRequest, SearchResponse, SearchResult,
    SearchTitles,
};
pub use settings::{
    DEFAULT_TEST_COUNT, DisplayMode, MAX_TEST_COUNT, ManageSettings, NavPlace, SettingsError,
    SettingsStore, SourcePrefs, SourceTab, VideoPath,
};
pub use storage::{ManageStorage, Places, Stalled, StorageError, StoragePlaces};
pub use streams::{
    AddonStreams, AddonSubtitles, Connection, FoundSubtitle, ListStreams, ReadSource, ReadSources,
    StreamError, StreamProvider, StreamTarget, StreamsError, StreamsQuery, StreamsReport,
    SubtitleFinder, TabSources,
};
pub use torrents::{
    CACHE_CHOICES_GB, LanguageMemory, SourceCodes, SourceLanguages, TORRENT_WARNING, TorrentEngine,
    TorrentError, Torrents, TrackInfo, Tracks, code_languages, source_codes, track_codes,
};
