import AVFoundation

/// Anki's {{tts}} in the app, with iOS's own voices. The web view's speech synthesis stays
/// silent with the ring/silent switch on silent and until the page is tapped; this, like
/// Anki itself, plays as spoken audio (the `.playback` category) whenever a card asks.
final class Speech: NSObject, AVSpeechSynthesizerDelegate {
    static let shared = Speech()

    private let synth = AVSpeechSynthesizer()
    /// The page's id of each utterance, to tell it when that one is done.
    private var ids: [ObjectIdentifier: String] = [:]
    /// Called on the main thread with the id of an utterance that ended or was stopped.
    var finished: ((String) -> Void)?

    private override init() {
        super.init()
        synth.delegate = self
    }

    /// Sounds and speech are heard with the switch on silent too, as in Anki.
    static func configureAudio() {
        try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .spokenAudio, options: [.duckOthers])
    }

    /// `lang` as Anki writes it (zh_CN); `voices` Anki's voice names (Apple_Tingting …);
    /// `speed` Anki's speed (1 = normal).
    func speak(id: String, text: String, lang: String, voices: [String], speed: Double?) {
        let utterance = AVSpeechUtterance(string: text)
        utterance.voice = Self.voice(lang: lang, names: voices)
        if let speed, speed > 0 {
            let rate = Double(AVSpeechUtteranceDefaultSpeechRate) * speed
            utterance.rate = Float(min(max(rate, Double(AVSpeechUtteranceMinimumSpeechRate)), Double(AVSpeechUtteranceMaximumSpeechRate)))
        }
        synth.stopSpeaking(at: .immediate)
        // Again each time: the web view changes the category when it plays a sound itself.
        Self.configureAudio()
        try? AVAudioSession.sharedInstance().setActive(true)
        ids[ObjectIdentifier(utterance)] = id
        synth.speak(utterance)
    }

    /// Stops `id` if that is what's being said (nil: whatever is).
    func stop(id: String?) {
        if let id, !ids.values.contains(id) { return }
        synth.stopSpeaking(at: .immediate)
    }

    private static func voice(lang: String, names: [String]) -> AVSpeechSynthesisVoice? {
        let all = AVSpeechSynthesisVoice.speechVoices()
        let wanted = names.map { $0.replacingOccurrences(of: "Apple_", with: "").lowercased() }
        if let named = all.first(where: { wanted.contains($0.name.lowercased()) }) { return named }
        guard !lang.isEmpty else { return nil }
        let code = lang.replacingOccurrences(of: "_", with: "-")
        if let exact = AVSpeechSynthesisVoice(language: code) { return exact }
        let base = code.split(separator: "-").first.map(String.init) ?? code
        return all.first { $0.language.lowercased().hasPrefix(base.lowercased()) }
    }

    func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
        done(utterance)
    }

    func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didCancel utterance: AVSpeechUtterance) {
        done(utterance)
    }

    private func done(_ utterance: AVSpeechUtterance) {
        DispatchQueue.main.async { [self] in
            guard let id = ids.removeValue(forKey: ObjectIdentifier(utterance)) else { return }
            finished?(id)
        }
    }
}
