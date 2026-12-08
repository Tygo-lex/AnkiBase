//! Every message the engine shows the user (errors and confirmations), by key and language.
//!
//! `text(language, key, args)` takes the profile's language ("en", "nl"…; anything unknown
//! is English). `{0}`, `{1}`… in a message are replaced by `args`. Dutch is filled in per
//! key: an entry that still repeats the English text is marked `// nl` for a translator.

use std::cell::RefCell;

/// The web UI's languages (the server's SUPPORTED_LANGUAGES).
pub const LANGUAGES: &[&str] = &["en", "de", "fr", "es", "it", "pt", "ja", "zh", "nl"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    // The app
    NotFound,
    NoWebUi,
    PostOnly,
    PagesMissing,
    CollectionOpenFailed,
    EngineCrashed,
    NotAWebAddress,
    UpdateCheckFailed,
    NotInUpdateSource,
    InvalidPeriod,
    ImportNeedsServer,
    SharedDeckTitle,
    ImportedShared,
    LanguageChanged,
    LanguageInvalid,
    NeedsServer,
    // The server
    NoServerConnected,
    BadRequest,
    NeedsYourServer,
    OfflineDownload,
    OfflineNeedsServer,
    ServerAnswered,
    // Sessions
    UnknownSession,
    // Decks, notes and media
    DeckNotFoundNamed,
    DeckIdNotFound,
    NewNameEmpty,
    DeckDeleted,
    DeckRenamed,
    NoteHasNoField,
    NoTwoFieldNotetype,
    OnlyApkg,
    ColpkgNotSupported,
    Imported,
    CardNotFound,
    CardIdEaseRequired,
    InvalidNoteId,
    InvalidFileName,
    MediaNotFound,
    SendApkgAsForm,
    // AnkiWeb and sync
    AuthFailed,
    LoginFailed,
    SyncNotConfigured,
    CollectionNotOpen,
    InvalidSyncAddress,
    SyncCompleted,
    FullDownloadCompleted,
    FullUploadCompleted,
    LoggedIn,
    // Anki's pages
    PageMethodUnavailable,
    // The deck maker
    NoFrontBackNotetype,
    NotetypeNotFound,
    NoteNotFound,
    NoteEmpty,
    NoteDuplicate,
    NoteNotCloze,
    NoteMissingCloze,
    BadImage,
    NotetypeTooFewFields,
    // Quizlet modes on Anki decks
    DeckMissing,
    UnknownStudyMode,
    StateTooLarge,
    FewerThanTwoFields,
    EditInMaker,
    RenameInAnki,
    AddNotesInAnki,
    // The app's own plumbing
    BadConfig,
    NoLocalPort,
    CoreCrashedStarting,
    AppNotStarted,
    AppCrashed,
    TooBig,
    Forbidden,
    NotThisApp,
}

/// `key` in `language`, with `args` in place of `{0}`, `{1}`…
pub fn text(language: &str, key: Key, args: &[&str]) -> String {
    let template = match language_of(language) {
        Language::Dutch => dutch(key),
        Language::English => english(key),
    };
    args.iter().enumerate().fold(template.to_string(), |text, (i, arg)| text.replace(&format!("{{{i}}}"), arg))
}

enum Language {
    English,
    Dutch,
}

fn language_of(language: &str) -> Language {
    match language.split(['-', '_']).next().unwrap_or_default() {
        "nl" => Language::Dutch,
        _ => Language::English,
    }
}

/// A language the web UI has, else English.
pub fn supported(language: &str) -> &'static str {
    let code = language.split(['-', '_']).next().unwrap_or_default();
    LANGUAGES.iter().find(|l| **l == code).copied().unwrap_or("en")
}

thread_local! {
    /// The language of the request this thread is answering, for errors that come from
    /// Anki's library through `?` (see `Failure::from`).
    static CURRENT: RefCell<String> = RefCell::new("en".into());
}

/// Answer requests on this thread in `language` from now on.
pub fn set_current(language: &str) {
    CURRENT.with(|c| *c.borrow_mut() = language.to_string());
}

pub fn current() -> String {
    CURRENT.with(|c| c.borrow().clone())
}

fn english(key: Key) -> &'static str {
    use Key::*;
    match key {
        NotFound => "Not found",
        NoWebUi => "No web UI",
        PostOnly => "POST only",
        PagesMissing => "Anki's pages aren't in this build",
        CollectionOpenFailed => "Couldn't open the collection: {0}",
        EngineCrashed => "The Anki engine crashed on this request",
        NotAWebAddress => "{0} isn't a web address",
        UpdateCheckFailed => "Couldn't check for updates",
        NotInUpdateSource => "This app isn't in the update source",
        InvalidPeriod => "Invalid period",
        ImportNeedsServer => "Importing from an AnkiWeb link needs an AnkiBase server. Download the .apkg and import the file instead.",
        SharedDeckTitle => "AnkiWeb deck",
        ImportedShared => "Successfully imported \"{0}\"",
        LanguageChanged => "Language changed",
        LanguageInvalid => "Invalid language. Supported: {0}",
        NeedsServer => "This needs an AnkiBase server. Connect one in Settings → Server.",
        NoServerConnected => "No AnkiBase server is connected. Add one in Settings → Server.",
        BadRequest => "Bad request",
        NeedsYourServer => "This needs your AnkiBase server.",
        OfflineDownload => "You're offline. Downloading a deck needs an internet connection.",
        OfflineNeedsServer => "You're offline, and this needs your AnkiBase server. It works again once you're online.",
        ServerAnswered => "The server answered {0}",
        UnknownSession => "Unknown session",
        DeckNotFoundNamed => "No deck named {0}",
        DeckIdNotFound => "Deck not found: {0}",
        NewNameEmpty => "The new name is empty",
        DeckDeleted => "Deleted deck: {0}",
        DeckRenamed => "Renamed deck to: {0}",
        NoteHasNoField => "The note has no field named {0}",
        NoTwoFieldNotetype => "No note type with two fields found",
        OnlyApkg => "Only .apkg files are supported",
        ColpkgNotSupported => "That's a whole collection backup (.colpkg). Export a deck as .apkg instead.",
        Imported => "Imported {0}: {1} new notes, {2} updated",
        CardNotFound => "Card not found",
        CardIdEaseRequired => "card_id and ease (1-4) required",
        InvalidNoteId => "Invalid note id",
        InvalidFileName => "Invalid file name",
        MediaNotFound => "Media file not found",
        SendApkgAsForm => "Send the .apkg file as multipart form data (field \"file\")",
        AuthFailed => "AnkiWeb didn't accept the saved login. Log in to AnkiWeb again.",
        LoginFailed => "Couldn't log in. Check the username and password.",
        SyncNotConfigured => "AnkiWeb sync not configured. Please configure AnkiWeb login first.",
        CollectionNotOpen => "The collection isn't open",
        InvalidSyncAddress => "{0} isn't a valid sync server address",
        SyncCompleted => "Sync completed",
        FullDownloadCompleted => "Full download completed - local data overwritten with AnkiWeb",
        FullUploadCompleted => "Full upload completed - AnkiWeb overwritten with local data",
        LoggedIn => "Logged in",
        PageMethodUnavailable => "{0} isn't available to pages.",
        NoFrontBackNotetype => "No note type with a front and back field found",
        NotetypeNotFound => "Note type not found: {0}",
        NoteNotFound => "Note not found",
        NoteEmpty => "Cannot create note because it is empty",
        NoteDuplicate => "Cannot create note because it is a duplicate",
        NoteNotCloze => "Cannot create note: a field has a cloze but isn't a cloze field",
        NoteMissingCloze => "Cannot create note: a cloze note needs at least one cloze deletion",
        BadImage => "The image isn't valid base64 data",
        NotetypeTooFewFields => "The note type has fewer than two fields",
        DeckMissing => "Deck not found",
        UnknownStudyMode => "Unknown study mode",
        StateTooLarge => "State too large",
        FewerThanTwoFields => "Note has fewer than two fields",
        EditInMaker => "Edit this card in the deck maker",
        RenameInAnki => "Rename the Anki deck instead",
        AddNotesInAnki => "Add notes to the Anki deck instead",
        BadConfig => "Bad config: {0}",
        NoLocalPort => "Couldn't open a local port: {0}",
        CoreCrashedStarting => "The app's core crashed while starting",
        AppNotStarted => "The app hasn't started",
        AppCrashed => "The app crashed on this request",
        TooBig => "That's too big",
        Forbidden => "Forbidden",
        NotThisApp => "Not this app",
    }
}

fn dutch(key: Key) -> &'static str {
    use Key::*;
    match key {
        NotFound => "Not found", // nl
        NoWebUi => "No web UI", // nl
        PostOnly => "POST only", // nl
        PagesMissing => "Anki's pages aren't in this build", // nl
        CollectionOpenFailed => "Couldn't open the collection: {0}", // nl
        EngineCrashed => "The Anki engine crashed on this request", // nl
        NotAWebAddress => "{0} isn't a web address", // nl
        UpdateCheckFailed => "Couldn't check for updates", // nl
        NotInUpdateSource => "This app isn't in the update source", // nl
        InvalidPeriod => "Invalid period", // nl
        ImportNeedsServer => "Importing from an AnkiWeb link needs an AnkiBase server. Download the .apkg and import the file instead.", // nl
        SharedDeckTitle => "AnkiWeb deck", // nl
        ImportedShared => "Successfully imported \"{0}\"", // nl
        LanguageChanged => "Language changed", // nl
        LanguageInvalid => "Invalid language. Supported: {0}", // nl
        NeedsServer => "This needs an AnkiBase server. Connect one in Settings → Server.", // nl
        NoServerConnected => "No AnkiBase server is connected. Add one in Settings → Server.", // nl
        BadRequest => "Bad request", // nl
        NeedsYourServer => "This needs your AnkiBase server.", // nl
        OfflineDownload => "You're offline. Downloading a deck needs an internet connection.", // nl
        OfflineNeedsServer => "You're offline, and this needs your AnkiBase server. It works again once you're online.", // nl
        ServerAnswered => "The server answered {0}", // nl
        UnknownSession => "Unknown session", // nl
        DeckNotFoundNamed => "No deck named {0}", // nl
        DeckIdNotFound => "Deck not found: {0}", // nl
        NewNameEmpty => "The new name is empty", // nl
        DeckDeleted => "Deleted deck: {0}", // nl
        DeckRenamed => "Renamed deck to: {0}", // nl
        NoteHasNoField => "The note has no field named {0}", // nl
        NoTwoFieldNotetype => "No note type with two fields found", // nl
        OnlyApkg => "Only .apkg files are supported", // nl
        ColpkgNotSupported => "That's a whole collection backup (.colpkg). Export a deck as .apkg instead.", // nl
        Imported => "Imported {0}: {1} new notes, {2} updated", // nl
        CardNotFound => "Card not found", // nl
        CardIdEaseRequired => "card_id and ease (1-4) required", // nl
        InvalidNoteId => "Invalid note id", // nl
        InvalidFileName => "Invalid file name", // nl
        MediaNotFound => "Media file not found", // nl
        SendApkgAsForm => "Send the .apkg file as multipart form data (field \"file\")", // nl
        AuthFailed => "AnkiWeb didn't accept the saved login. Log in to AnkiWeb again.", // nl
        LoginFailed => "Couldn't log in. Check the username and password.", // nl
        SyncNotConfigured => "AnkiWeb sync not configured. Please configure AnkiWeb login first.", // nl
        CollectionNotOpen => "The collection isn't open", // nl
        InvalidSyncAddress => "{0} isn't a valid sync server address", // nl
        SyncCompleted => "Sync completed", // nl
        FullDownloadCompleted => "Full download completed - local data overwritten with AnkiWeb", // nl
        FullUploadCompleted => "Full upload completed - AnkiWeb overwritten with local data", // nl
        LoggedIn => "Logged in", // nl
        PageMethodUnavailable => "{0} isn't available to pages.", // nl
        NoFrontBackNotetype => "No note type with a front and back field found", // nl
        NotetypeNotFound => "Note type not found: {0}", // nl
        NoteNotFound => "Note not found", // nl
        NoteEmpty => "Cannot create note because it is empty", // nl
        NoteDuplicate => "Cannot create note because it is a duplicate", // nl
        NoteNotCloze => "Cannot create note: a field has a cloze but isn't a cloze field", // nl
        NoteMissingCloze => "Cannot create note: a cloze note needs at least one cloze deletion", // nl
        BadImage => "The image isn't valid base64 data", // nl
        NotetypeTooFewFields => "The note type has fewer than two fields", // nl
        DeckMissing => "Deck not found", // nl
        UnknownStudyMode => "Unknown study mode", // nl
        StateTooLarge => "State too large", // nl
        FewerThanTwoFields => "Note has fewer than two fields", // nl
        EditInMaker => "Edit this card in the deck maker", // nl
        RenameInAnki => "Rename the Anki deck instead", // nl
        AddNotesInAnki => "Add notes to the Anki deck instead", // nl
        BadConfig => "Bad config: {0}", // nl
        NoLocalPort => "Couldn't open a local port: {0}", // nl
        CoreCrashedStarting => "The app's core crashed while starting", // nl
        AppNotStarted => "The app hasn't started", // nl
        AppCrashed => "The app crashed on this request", // nl
        TooBig => "That's too big", // nl
        Forbidden => "Forbidden", // nl
        NotThisApp => "Not this app", // nl
    }
}
