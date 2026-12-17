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
    BadLanguage,
    NotetypeTooFewFields,
    // Quizlet modes on Anki decks
    DeckMissing,
    UnknownStudyMode,
    StateTooLarge,
    FewerThanTwoFields,
    EditInMaker,
    FieldsInvalid,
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
        BadLanguage => "A pronunciation language looks like nl_NL, zh_CN or en",
        NotetypeTooFewFields => "The note type has fewer than two fields",
        DeckMissing => "Deck not found",
        UnknownStudyMode => "Unknown study mode",
        StateTooLarge => "State too large",
        FewerThanTwoFields => "Note has fewer than two fields",
        EditInMaker => "Edit this card in the deck maker",
        FieldsInvalid => "Choose at least one field of this deck for the term and for the definition",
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
        NotFound => "Niet gevonden",
        NoWebUi => "Geen web-UI",
        PostOnly => "Alleen POST",
        PagesMissing => "De pagina's van Anki zitten niet in deze build",
        CollectionOpenFailed => "Kon de verzameling niet openen: {0}",
        EngineCrashed => "De Anki-engine is gecrasht bij dit verzoek",
        NotAWebAddress => "{0} is geen webadres",
        UpdateCheckFailed => "Kon niet controleren op updates",
        NotInUpdateSource => "Deze app staat niet in de updatebron",
        InvalidPeriod => "Ongeldige periode",
        ImportNeedsServer => "Importeren vanaf een AnkiWeb-link vereist een AnkiBase-server. Download het .apkg-bestand en importeer dat bestand.",
        SharedDeckTitle => "AnkiWeb-deck",
        ImportedShared => "\"{0}\" is geïmporteerd",
        LanguageChanged => "Taal gewijzigd",
        LanguageInvalid => "Ongeldige taal. Ondersteund: {0}",
        NeedsServer => "Hiervoor heb je een AnkiBase-server nodig. Koppel er een via Instellingen → Server.",
        NoServerConnected => "Er is geen AnkiBase-server gekoppeld. Voeg er een toe via Instellingen → Server.",
        BadRequest => "Ongeldig verzoek",
        NeedsYourServer => "Hiervoor heb je je AnkiBase-server nodig.",
        OfflineDownload => "Je bent offline. Een deck downloaden vereist een internetverbinding.",
        OfflineNeedsServer => "Je bent offline en hiervoor heb je je AnkiBase-server nodig. Het werkt weer zodra je online bent.",
        ServerAnswered => "De server antwoordde {0}",
        UnknownSession => "Onbekende sessie",
        DeckNotFoundNamed => "Geen deck met de naam {0}",
        DeckIdNotFound => "Deck niet gevonden: {0}",
        NewNameEmpty => "De nieuwe naam is leeg",
        DeckDeleted => "Deck verwijderd: {0}",
        DeckRenamed => "Deck hernoemd naar: {0}",
        NoteHasNoField => "De notitie heeft geen veld met de naam {0}",
        NoTwoFieldNotetype => "Geen notitietype met twee velden gevonden",
        OnlyApkg => "Alleen .apkg-bestanden worden ondersteund",
        ColpkgNotSupported => "Dit is een volledige verzamelingsback-up (.colpkg). Exporteer in plaats daarvan een deck als .apkg.",
        Imported => "{0} geïmporteerd: {1} nieuwe notities, {2} bijgewerkt",
        CardNotFound => "Kaart niet gevonden",
        CardIdEaseRequired => "card_id en ease (1-4) zijn verplicht",
        InvalidNoteId => "Ongeldig notitie-id",
        InvalidFileName => "Ongeldige bestandsnaam",
        MediaNotFound => "Mediabestand niet gevonden",
        SendApkgAsForm => "Stuur het .apkg-bestand als multipart-formulierdata (veld \"file\")",
        AuthFailed => "AnkiWeb accepteerde de opgeslagen login niet. Log opnieuw in op AnkiWeb.",
        LoginFailed => "Inloggen mislukt. Controleer de gebruikersnaam en het wachtwoord.",
        SyncNotConfigured => "AnkiWeb-synchronisatie is niet ingesteld. Stel eerst je AnkiWeb-login in.",
        CollectionNotOpen => "De verzameling is niet geopend",
        InvalidSyncAddress => "{0} is geen geldig adres van een synchronisatieserver",
        SyncCompleted => "Synchronisatie voltooid",
        FullDownloadCompleted => "Volledige download voltooid: lokale gegevens overschreven met AnkiWeb",
        FullUploadCompleted => "Volledige upload voltooid: AnkiWeb overschreven met lokale gegevens",
        LoggedIn => "Ingelogd",
        PageMethodUnavailable => "{0} is niet beschikbaar voor pagina's.",
        NoFrontBackNotetype => "Geen notitietype met een voorkant- en achterkantveld gevonden",
        NotetypeNotFound => "Notitietype niet gevonden: {0}",
        NoteNotFound => "Notitie niet gevonden",
        NoteEmpty => "Kan de notitie niet aanmaken omdat die leeg is",
        NoteDuplicate => "Kan de notitie niet aanmaken omdat het een duplicaat is",
        NoteNotCloze => "Kan de notitie niet aanmaken: een veld heeft een cloze maar is geen clozeveld",
        NoteMissingCloze => "Kan de notitie niet aanmaken: een clozenotitie heeft minstens één clozeverwijdering nodig",
        BadImage => "De afbeelding is geen geldige base64-data",
        BadLanguage => "Een uitspraaktaal ziet eruit als nl_NL, zh_CN of en",
        NotetypeTooFewFields => "Het notitietype heeft minder dan twee velden",
        DeckMissing => "Deck niet gevonden",
        UnknownStudyMode => "Onbekende studiemodus",
        StateTooLarge => "Status is te groot",
        FewerThanTwoFields => "Notitie heeft minder dan twee velden",
        EditInMaker => "Bewerk deze kaart in de deckmaker",
        FieldsInvalid => "Kies voor de term en de definitie minstens één veld van dit deck",
        RenameInAnki => "Hernoem in plaats daarvan het Anki-deck",
        AddNotesInAnki => "Voeg in plaats daarvan notities toe aan het Anki-deck",
        BadConfig => "Ongeldige configuratie: {0}",
        NoLocalPort => "Kon geen lokale poort openen: {0}",
        CoreCrashedStarting => "De kern van de app is gecrasht tijdens het opstarten",
        AppNotStarted => "De app is nog niet gestart",
        AppCrashed => "De app is gecrasht bij dit verzoek",
        TooBig => "Dat is te groot",
        Forbidden => "Geen toegang",
        NotThisApp => "Niet deze app",
    }
}
