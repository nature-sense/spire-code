import SwiftUI
import AppKit
import UniformTypeIdentifiers

/// The one thing a project type needs before it exists: **a name, and somewhere to put it** — except
/// for an ESP-IDF **application**, which starts with the file that says what it *is*.
///
/// Not a wizard. The type was decided by the row that opened this, and asking again would be the
/// tree of questions the flat list replaced. What is left is a name and a location — and the location
/// is not even asked when the folder is already open, because an empty project being given a structure
/// knows where it lives. An ESP-IDF **application** is the one type whose product is a
/// **composition**, so its first step is the `composition.spire` that *is* the design: open it,
/// review it, and only then say what it is called, where it goes and which library it builds
/// against. There is no model in that step: a design is a file a person writes or edits, and the
/// prose that explains it lives in that file.
struct CreateProjectSheet: View {
    @Environment(SpireBridge.self) private var bridge
    @Environment(AppTheme.self) private var theme
    @Environment(\.dismiss) private var dismiss

    let type: ProjectType
    /// The `ProjectStructure` key the row carried, passed rather than read off `type` so this sheet
    /// cannot be opened for a row that has none.
    let structure: String
    /// The directory the project goes in. Folded into the root as `<location>/<name>`, except when
    /// it is the project itself — an open, empty folder being given a structure — and then it is the
    /// root unchanged and the sheet stops asking.
    let fixedLocation: String?

    @State private var name: String
    @State private var location: String?
    @State private var failure: String?
    /// **The core's own words, when the tree already had a design** — see
    /// [`ScaffoldSpec.designWarning`]. Not a failure: the tree keeps its design (that is the rule,
    /// and a design changes by editing `composition.spire`), so nothing is refused, undone or
    /// re-run. But the review step showed the *dropped* decomposition, and a person handed a project
    /// with no note has been told the wrong thing about their own project. Shown while the rest of
    /// the pipeline runs — a scaffold is instant and the fill and the build are not, so the notice
    /// sits on screen for the whole of it — and kept in [`creationLog`], which is the account of the
    /// run that outlives it.
    @State private var designWarning: String?
    @State private var isCreating = false
    @FocusState private var nameFocused: Bool

    /// The component library an ESP-IDF **application** is built against.
    ///
    /// Optional, and asked for here rather than assumed: an application that names no library still
    /// scaffolds — its `CMakeLists.txt` says "No library named" rather than reaching for a sibling
    /// that may not exist — but a library is the whole difference between an application that
    /// composes someone's components and one that has to grow its own.
    @State private var library: String?

    /// Where the wizard is. Every other type goes form → created; an ESP-IDF **application** goes
    /// open → review → created, because its composition is read and confirmed *before* the tree it
    /// describes exists. That ordering is the whole point: a person says yes to a decomposition rather
    /// than to a pile of generated code — so the file comes first, and the name and the place are what
    /// it is given on the review screen.
    ///
    /// Not `private`: the primary button's rule is a pure function of the stage, and it is pinned by a
    /// test — see [`primaryEnabled`], which is where the rule that used to be missing lives.
    enum Stage { case form, review, creating }

    @State private var stage: Stage = .form

    /// One line of [`creationLog`]: when it happened, what happened, and — on the line that closes a
    /// phase — how long that phase took.
    ///
    /// Kept as data rather than a pre-formatted string so the view can colour it and a test can pin
    /// the format without a view. The `kind` is what the line *is*, and it is also how it is drawn:
    /// a phase opening, a phase closing, an item that landed, or one that did not.
    struct CreationLogLine: Identifiable {
        enum Kind { case phase, done, ok, failed }

        let id = UUID()
        /// The wall-clock moment the line was written.
        let stamp: Date
        /// The line's text, without the stamp or the duration — those are the view's to add.
        let text: String
        /// The phase's own duration, on the line that closes it; `nil` on the line that opens one.
        let elapsed: TimeInterval?
        let kind: Kind

        /// `14:09:37  12s  Filled: 8 step(s) planned` — the one line the view draws.
        var rendered: String {
            var out = CreateProjectSheet.logStamp(stamp)
            if let elapsed { out += "  " + CreateProjectSheet.durationText(elapsed) }
            return out + "  " + text
        }
    }

    /// The in-view bound on [`creationLog`]. Long enough to hold a whole creation — a design, a fill,
    /// a scaffold and a first build's own lines — and short enough that a chatty stream cannot grow
    /// view state without bound. The file log is the unbounded one.
    static let logLimit = 400

    /// The design as it came back — for reading — and the spec as it must go back, **untouched**: what
    /// was reviewed is what gets scaffolded, with no round trip through the decoded type in between.
    @State private var design: ApplicationDesign?
    @State private var designSpec: [String: Any]?

    /// **The door the reviewed design came through**, named by the core and carried back with the spec
    /// it decided (`composition_file` — the name for a file a person wrote, which is now the only door
    /// there is; `answers` and `model` are names a graph written while the design form existed may
    /// carry). The scaffold records it as the decision behind the composition it writes, and nothing in
    /// a composition says who chose it — so it travels beside the spec rather than being re-derived.
    @State private var designSource: String?

    /// The `composition.spire` a person opened. Shown **at review** — the step where the design is
    /// read, and so where it matters which file it came from — and cleared by `backToForm`, alongside
    /// the design itself.
    @State private var loadedComposition: String?

    /// The **goal** the fill is handed: the composition's own `justification`.
    ///
    /// The fill is told *why* this application exists beside the composition it is filling, and the
    /// file states it — which is exactly the sentence to pass on, rather than an empty string nothing
    /// would back. `nil` when the composition justifies nothing, and [`create`] then hands the fill a
    /// plain instruction instead of an empty string.
    @State private var loadedGoal: String?

    /// What the creation pipeline is doing, as one word for the current phase. The phases are worth
    /// naming: a scaffold is instant and a fill is a model call, and a person watching deserves to
    /// know which one they are waiting on. The *history* of those phases — each with the time it
    /// took — is [`creationLog`], which is what turns a long wait into an account of where it went.
    @State private var progress: String?

    /// Every phase the pipeline has run, in order, as the sheet watched it.
    ///
    /// The single `progress` line answers "what is it doing *now*"; this answers the question a long
    /// wait actually raises — "what have the minutes gone on?". A design and a fill are model round
    /// trips and a first build is a compile, and none of the three says so on its own; a line per
    /// phase, with its stamp and its own duration, does. Bounded, because a first build streams a
    /// line at a time and view state is not a log file (the file is `spire-scaffold.log`).
    @State private var creationLog: [CreationLogLine] = []

    /// The last line the build streamed, so a first build that compiles the framework and whatever
    /// the composition pinned from source reads as forward motion rather than a still spinner. Fed
    /// by the same live stream the dashboard's Build panel consumes — see [`buildAndRepair`], which
    /// owns it for the length of the build and no longer.
    @State private var liveBuildLine: String?

    /// True only while the *first* build is running. It gates the note that explains why that build is
    /// slow, which is worth saying only for the build that pays for it — the rebuild after a repair
    /// reuses the work and finishes in seconds.
    @State private var firstBuild = false

    /// Why *this* first build is slow, said in terms of what the manifest actually pinned — written
    /// from the finalized dependency list, because before the manifest is finalized the answer is the
    /// scaffold's guess (the board's BSP unconditionally) rather than the composition's. `nil` until
    /// the dependencies are settled; the build only runs after they are.
    @State private var firstBuildNote: String?

    /// When a build line last reached [`creationLog`], which is what thins the build's stream to a
    /// readable cadence — see [`appendBuildLine`].
    @State private var lastBuildLogAt: Date?

    init(type: ProjectType, structure: String, fixedLocation: String? = nil) {
        self.type = type
        self.structure = structure
        self.fixedLocation = fixedLocation
        // An open folder already has a name — its own — so the field starts filled in rather than
        // empty. It is still editable: the directory and the project's name are different things.
        _name = State(initialValue: fixedLocation.map { ($0 as NSString).lastPathComponent } ?? "")
        _location = State(initialValue: fixedLocation)
        // An application starts with the shared library already chosen; every other type has no field
        // for one. Still editable — see `defaultLibrary`.
        _library = State(initialValue: Self.defaultLibrary(for: structure))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            VStack(alignment: .leading, spacing: 4) {
                Text(type.title).font(.title3.weight(.semibold))
                Text(type.subtitle).font(.caption).foregroundStyle(theme.textSecondary)
            }

            switch stage {
            case .form:
                // **An application starts with the file.** The composition *is* the design; the name
                // and the place are what it is *given*, so they are asked for on the review screen,
                // beside the Create button they enable. Every other type has no design and keeps the
                // plain form.
                if isApplication {
                    loadCompositionField
                } else {
                    nameField
                    if fixedLocation == nil { locationField }
                    if let root = resolvedRoot, nameIsValid {
                        Text("Creates \(root)")
                            .font(.caption2)
                            .foregroundStyle(theme.textTertiary)
                            .lineLimit(2)
                            .truncationMode(.middle)
                    }
                }
            case .review:
                // **What it is called, and where it goes.** The file came first, so these are the
                // review screen's: the root the Create button needs is filled in on the same page
                // that offers it, rather than gating the open and stranding the review.
                nameField
                if fixedLocation == nil { locationField }
                libraryField
                if let root = resolvedRoot, nameIsValid {
                    Text("Creates \(root)")
                        .font(.caption2)
                        .foregroundStyle(theme.textTertiary)
                        .lineLimit(2)
                        .truncationMode(.middle)
                }
                // **Where the design came from.** A person confirming a decomposition is told which file
                // it arrived through — that file is the thing to edit if they disagree with any of it.
                if let loadedComposition {
                    Text("Opened from \(loadedComposition) — the design below is that file's.")
                        .font(.caption2)
                        .foregroundStyle(theme.textTertiary)
                        .lineLimit(2)
                        .truncationMode(.middle)
                        .textSelection(.enabled)
                }
                if let design { DesignReviewView(design: design) }
                // A design with components to write and nowhere to write them. Not a refusal — the
                // person may have a library elsewhere — but the one thing about this design that a build
                // will complain about later, said now.
                if let design, library == nil, !design.componentsToWrite.isEmpty {
                    Text(
                        "No component library is chosen, and this design has to write "
                            + "\(design.componentsToWrite.count) component"
                            + (design.componentsToWrite.count == 1 ? "" : "s")
                            + ": \(design.componentsToWrite.map(\.id).joined(separator: ", ")). "
                            + "Choose the library above — this design's components are written into it."
                    )
                    .font(.caption2)
                    .foregroundStyle(.orange)
                    .fixedSize(horizontal: false, vertical: true)
                }
            case .creating:
                if let root = resolvedRoot, nameIsValid {
                    Text("Creates \(root)")
                        .font(.caption2)
                        .foregroundStyle(theme.textTertiary)
                        .lineLimit(2)
                        .truncationMode(.middle)
                }
                HStack(spacing: 8) {
                    if isCreating { ProgressView().controlSize(.small) }
                    Text(progress ?? "Creating…")
                        .font(.caption)
                        .foregroundStyle(theme.textSecondary)
                }
                // **Why the wait is long, and what it is doing right now.** A first ESP-IDF build
                // compiles the framework — and, when the composition pinned one, a board's BSP and
                // its whole peripheral stack with it — from source, so it costs minutes where every
                // later build costs seconds. Said in the terms the *finalized* manifest settled,
                // because a sensor-only composition that pins nothing managed is the framework alone
                // and naming a BSP it never pulled is the kind of note a person stops believing.
                if firstBuild, let firstBuildNote {
                    Text(firstBuildNote)
                        .font(.caption2)
                        .foregroundStyle(theme.textTertiary)
                        .fixedSize(horizontal: false, vertical: true)
                }
                if let liveBuildLine {
                    Text(liveBuildLine)
                        .font(.system(.caption2, design: .monospaced))
                        .foregroundStyle(theme.textTertiary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .textSelection(.enabled)
                }
                // The account of the wait: every phase, its stamp, and how long it took. This is what
                // the sheet was missing — a still spinner for a model call and a still spinner for a
                // build look the same, and the log is the one thing that tells them apart.
                creationLogView
            }

            if let failure {
                Text(failure)
                    .font(.caption)
                    .foregroundStyle(.red)
                    // A build failure carries the toolchain's own text, and the note that names its fix
                    // — `make run-idf` — sits at the *end* of it, so the cap has to leave room for the
                    // whole diagnosis rather than cutting the one line worth acting on. The text is
                    // selectable and copies whole even where the sheet cannot draw all of it.
                    .lineLimit(24)
                    .fixedSize(horizontal: false, vertical: true)
                    .textSelection(.enabled)
            }

            // **The core says the tree already had a design.** Not a failure — the tree keeps its
            // design and the pipeline carries on — but the one thing about this run a person has to
            // know, so it is drawn in the same place as a failure and in the same voice: amber, and
            // selectable so it can be read and quoted rather than only glanced at.
            if let designWarning {
                Text(designWarning)
                    .font(.caption2)
                    .foregroundStyle(.orange)
                    .fixedSize(horizontal: false, vertical: true)
                    .textSelection(.enabled)
            }

            HStack(spacing: 8) {
                if isCreating {
                    ProgressView().controlSize(.small)
                }
                Spacer(minLength: 0)
                Button("Cancel") { dismiss() }
                    .keyboardShortcut(.cancelAction)
                    .disabled(isCreating)
                // A design is a proposal, not a commitment: going back to the form is a first-class
                // action rather than a cancel-and-start-over, so another composition can be opened.
                if stage == .review {
                    Button("Open another…") { backToForm() }
                        .disabled(isCreating)
                }
                Button(primaryLabel) { primaryAction() }
                    .keyboardShortcut(.defaultAction)
                    .disabled(!canProceed)
            }
        }
        .padding(20)
        .frame(width: isApplication ? 560 : 460)
        .background(theme.background)
    }

    // MARK: - The form

    private var nameField: some View {
        VStack(alignment: .leading, spacing: 6) {
            SectionHeading("Name")
            TextField("my-project", text: $name)
                .textFieldStyle(.roundedBorder)
                .focused($nameFocused)
        }
        // Focused wherever the field appears — the plain form, and the review screen an application
        // reaches after opening its composition, where the name is the first thing still missing.
        .onAppear { nameFocused = true }
    }

    private var locationField: some View {
        VStack(alignment: .leading, spacing: 6) {
            SectionHeading("Location")
            HStack(spacing: 8) {
                Text(location ?? "Not chosen")
                    .font(.caption)
                    .foregroundStyle(location == nil ? theme.textTertiary : theme.textSecondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .frame(maxWidth: .infinity, alignment: .leading)
                Button("Choose…") { chooseLocation() }
            }
            Text("Required: the project is written there, as <location>/<name>.")
                .font(.caption2)
                .foregroundStyle(theme.textTertiary)
        }
    }

    private var libraryField: some View {
        VStack(alignment: .leading, spacing: 6) {
            SectionHeading("Component library")
            HStack(spacing: 8) {
                Text(library ?? "None — this application grows its own components")
                    .font(.caption)
                    .foregroundStyle(library == nil ? theme.textTertiary : theme.textSecondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .frame(maxWidth: .infinity, alignment: .leading)
                Button("Choose…") { chooseLibrary() }
            }
        }
    }


    /// **Step one of an application**: the `composition.spire` a person wrote.
    ///
    /// This is the only door into an application's design, and it is a *file* — the same file the
    /// scaffold writes and a project is edited through, so opening it and reviewing it is the same
    /// review, by the same rules the core reads a project's own file by. There is no model in this
    /// step: nothing is designed, because the design is written down.
    ///
    /// Nothing has to be filled in first. The name, the place and the library are asked for on the
    /// review screen this lands on — where the Create button they enable is on the same page.
    private var loadCompositionField: some View {
        VStack(alignment: .leading, spacing: 6) {
            SectionHeading("Composition")
            HStack(spacing: 8) {
                Text("None opened — open the `composition.spire` that states this application's design")
                    .font(.caption)
                    .foregroundStyle(theme.textTertiary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .frame(maxWidth: .infinity, alignment: .leading)
                Button("Open…") { loadComposition() }
                    // **Not gated on the root.** The file is the design and it is what this sheet
                    // asks for first; the name and the location are asked for on the review screen
                    // it lands on, so there is no review Create button left stranded.
                    .disabled(isCreating)
            }
            Text(
                "A `composition.spire` — the file the scaffold writes and a person edits. "
                    + "Opening one goes straight to its review, where the project is named and "
                    + "given a place before any of it is written."
            )
            .font(.caption2)
            .foregroundStyle(theme.textTertiary)
            .fixedSize(horizontal: false, vertical: true)
        }
    }

    // MARK: - The creation log

    /// The log, as the sheet draws it: one monospaced line per phase, newest at the bottom.
    ///
    /// Auto-scrolled, because the interesting line is always the last one; selectable, because the
    /// reason a creation stopped is often a line a person wants to paste somewhere. Hidden while
    /// there is nothing to say, so the stages that never create do not grow a panel for no reason.
    @ViewBuilder
    private var creationLogView: some View {
        if !creationLog.isEmpty {
            ScrollViewReader { proxy in
                ScrollView {
                    VStack(alignment: .leading, spacing: 1) {
                        ForEach(creationLog) { line in
                            Text(line.rendered)
                                .font(.system(.caption2, design: .monospaced))
                                .foregroundStyle(colour(for: line.kind))
                                .textSelection(.enabled)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .id(line.id)
                        }
                    }
                    .padding(8)
                }
                .frame(height: 180)
                .background(
                    RoundedRectangle(cornerRadius: 4)
                        .fill(theme.textTertiary.opacity(0.06))
                )
                .onChange(of: creationLog.last?.id) { _, _ in
                    // Keyed on the newest line's identity, not the count: once the log is at its cap
                    // the count stops changing and a count-keyed scroll would stop following it.
                    guard let last = creationLog.last else { return }
                    proxy.scrollTo(last.id, anchor: .bottom)
                }
            }
        }
    }

    /// How a log line is drawn: a failure is the one thing worth a colour, and a phase is told apart
    /// from its own result so the eye can find the boundaries.
    private func colour(for kind: CreationLogLine.Kind) -> Color {
        switch kind {
        case .phase: return theme.textSecondary
        case .done, .ok: return theme.textTertiary
        case .failed: return .red
        }
    }

    /// Open a phase: one line saying what is starting, and the clock it started on.
    ///
    /// Returns the start, which the caller hands back to [`finish`] so the phase's own duration lands
    /// on the line that closes it. Called on the main actor — every phase boundary already is.
    @discardableResult
    private func open(_ text: String) -> Date {
        appendLogLine(text, kind: .phase)
        progress = text
        return Date()
    }

    /// Close a phase: one line saying how it ended, and how long it took.
    private func finish(_ text: String, since start: Date, kind: CreationLogLine.Kind = .done) {
        appendLogLine(text, kind: kind, elapsed: Date().timeIntervalSince(start))
    }

    /// Append one line, bounded.
    ///
    /// A repeated line is dropped: the build's consumer is called on every poll and the line it
    /// carries rarely changes between two of them, so an un-deduped log would be mostly one line
    /// repeated. The oldest lines fall off the front past [`logLimit`], because the newest are the
    /// ones worth the room.
    private func appendLogLine(
        _ text: String,
        kind: CreationLogLine.Kind = .done,
        elapsed: TimeInterval? = nil
    ) {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, creationLog.last?.text != trimmed else { return }
        creationLog.append(CreationLogLine(stamp: Date(), text: trimmed, elapsed: elapsed, kind: kind))
        if creationLog.count > Self.logLimit {
            creationLog.removeFirst(creationLog.count - Self.logLimit)
        }
    }

    /// A build line, thinned for the log: at most one every couple of seconds.
    ///
    /// The log is a phase story — design, fill, verify, build — and a compile has something to say
    /// every fraction of a second, so transcribing the stream would push the phases that took the
    /// *model calls* off the top within one build. The streamed lines reach the log as a sample; the
    /// pinned line above it is the unthinned "right now", and the file log is the full record.
    private func appendBuildLine(_ text: String) {
        let now = Date()
        if let last = lastBuildLogAt, now.timeIntervalSince(last) < 2 { return }
        lastBuildLogAt = now
        appendLogLine(text, kind: .ok)
    }

    /// The one project type whose product is a *composition*: an ESP-IDF application is built
    /// against a component library, and naming it is what lets the library's `SPIRE.md` reach the
    /// model when the project is filled. Every other type is complete on its own.
    private static let applicationStructure = "idf_application"

    /// The library an ESP-IDF **application** is built against by default: the shared `spire-idf` under
    /// the user's home, where this machine's framework and own drivers live. `nil` for every other type
    /// — they have no library field at all.
    ///
    /// A default rather than a blank, because the ordinary application *does* build on that library: an
    /// application that names no library has to grow its own copy of the framework and the drivers, which
    /// is the outcome the field exists to avoid. It stays editable — a library elsewhere is one click
    /// away.
    static func defaultLibrary(for structure: String) -> String? {
        guard structure == applicationStructure else { return nil }
        return FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent("naturesense/spire/spire-idf").path
    }

    private var trimmedName: String {
        name.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// A name has to be a name. A slash would turn it into a path — `<location>/a/b` — and the
    /// project would not be where the sheet said it would be.
    private var nameIsValid: Bool {
        !trimmedName.isEmpty && !trimmedName.contains("/") && !trimmedName.hasPrefix(".")
    }

    /// The directory the scaffold is written into. The core creates it if it does not exist, so this
    /// is `<location>/<name>` even on the first run.
    private var resolvedRoot: String? {
        if let fixedLocation { return fixedLocation }
        guard let location, nameIsValid else { return nil }
        return (location as NSString).appendingPathComponent(trimmedName)
    }

    private var canCreate: Bool { resolvedRoot != nil && nameIsValid && !isCreating }

    /// Whether this sheet is creating a *composition* — the one type whose product is decided before
    /// its tree exists, and so the one type whose design is a file a person hands in.
    private var isApplication: Bool { structure == Self.applicationStructure }

    /// What the primary button says. An application's design is a **file** a person opens and approves;
    /// creating is what follows a yes.
    private var primaryLabel: String {
        if !isApplication { return "Create" }
        return stage == .review ? "Create" : "Open a composition…"
    }

    /// The primary button's rule, as a **pure function** — `false` disables it.
    ///
    /// An application opens **first**: the button on the form is "Open a composition…" and it is
    /// always available, because the file is the design and there is nothing to fill in before it.
    /// The name and the location are asked for on the **review** screen — the same page as the Create
    /// button they enable — so the rule that used to be the form's (require the root before opening,
    /// because a review with no location field could never be created) is now the review's.
    static func primaryEnabled(
        stage: Stage,
        isApplication: Bool,
        isCreating: Bool,
        canCreate: Bool
    ) -> Bool {
        if isCreating { return false }
        if !isApplication { return canCreate }
        switch stage {
        case .form:
            // No design yet: the button opens the panel, and the panel needs nothing from here.
            return true
        case .review:
            // The design is opened; creating it needs a name and somewhere to put it.
            return canCreate
        default:
            return false
        }
    }

    private var canProceed: Bool {
        Self.primaryEnabled(
            stage: stage,
            isApplication: isApplication,
            isCreating: isCreating,
            canCreate: canCreate
        )
    }

    private func primaryAction() {
        guard isApplication else { return create() }
        if stage == .review { create() } else { loadComposition() }
    }

    private func backToForm() {
        stage = .form
        design = nil
        designSpec = nil
        designSource = nil
        failure = nil
        designWarning = nil
        // A design sent back is not the file that was opened: the form is where the next one comes
        // from, so what that file would have carried is cleared with it.
        loadedComposition = nil
        loadedGoal = nil
    }

    private func chooseLocation() {
        NSApp.activate(ignoringOtherApps: true)

        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = false
        panel.canCreateDirectories = true
        panel.prompt = "Choose"
        panel.message = "Choose the folder the project goes in"
        panel.directoryURL = location.map { URL(fileURLWithPath: $0) }
            ?? FileManager.default.homeDirectoryForCurrentUser

        if panel.runModal() == .OK, let url = panel.url {
            location = url.path
        }
    }

    /// A library is a directory, like the location — its `SPIRE.md` is read from the root of it.
    private func chooseLibrary() {
        NSApp.activate(ignoringOtherApps: true)

        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = false
        panel.canCreateDirectories = false
        panel.prompt = "Choose"
        panel.message = "Choose the component library this application is built against"
        panel.directoryURL = location.map { URL(fileURLWithPath: $0) }
            ?? FileManager.default.homeDirectoryForCurrentUser

        if panel.runModal() == .OK, let url = panel.url {
            library = url.path
        }
    }

    /// **Open a `composition.spire`** and take it to review — the design, without a design call.
    ///
    /// The parse and the six rules are the **core's** (`createProject/ParseComposition`), deliberately:
    /// a second YAML reader in Swift would be a second, drifting answer to what a composition is, and
    /// the rule that matters is that a file opened here is held to exactly what one on a project tree
    /// is. A file that does not parse, or does not hold together, is refused by name and the wizard
    /// stays on the form — nothing was written, and the file is the thing to fix.
    ///
    /// A successful open lands on the **review** step: what a person approves is what gets scaffolded.
    private func loadComposition() {
        NSApp.activate(ignoringOtherApps: true)

        let panel = NSOpenPanel()
        panel.canChooseDirectories = false
        panel.canChooseFiles = true
        panel.allowsMultipleSelection = false
        panel.prompt = "Open"
        panel.message = "Choose the composition to review"
        panel.directoryURL = location.map { URL(fileURLWithPath: $0) }
            ?? FileManager.default.homeDirectoryForCurrentUser
        // `.spire` is unregistered on a fresh machine, so a `composition.spire` is undifferentiated
        // data to the system — filtering to `.yaml`/`.text` would grey out the very file this is for.
        // So the filter is asked for only when the system knows the type, and otherwise the panel is
        // left open: the core refuses anything that is not a composition, by name, which is a better
        // answer than a file a person cannot select.
        if let spire = UTType(filenameExtension: "spire") {
            panel.allowedContentTypes = [spire, .yaml, .json, .plainText, .text]
        }

        guard panel.runModal() == .OK, let url = panel.url else { return }
        let name = url.lastPathComponent
        let text: String
        do {
            text = try String(contentsOf: url, encoding: .utf8)
        } catch {
            failure = "\(name) could not be read: \(error.localizedDescription)"
            return
        }

        // A load is a run of its own, and it opens with where the design came from: the phases that
        // follow are about a composition nobody designed in this sheet.
        failure = nil
        designWarning = nil
        creationLog = []
        let started = open("Opening \(name)…")
        Task {
            let (design, spec, source, error) = await bridge.parseComposition(text: text, name: name)
            await MainActor.run {
                guard let design, let spec else {
                    let why = error ?? "the composition came back empty"
                    finish("Opening failed: \(why)", since: started, kind: .failed)
                    failure = why
                    return
                }
                // The spec goes back to the core **untouched**: what is reviewed is what is scaffolded.
                self.design = design
                self.designSpec = spec
                // …and so does the door the core named for this one: a file a person wrote.
                self.designSource = source
                self.loadedComposition = name
                // The file's own justification is the goal the fill is handed: a composition states
                // what it is, and the form's answers — the usual goal — were never filled in.
                let justification = design.justification?
                    .trimmingCharacters(in: .whitespacesAndNewlines)
                self.loadedGoal = (justification?.isEmpty == false) ? justification : nil
                finish(
                    "Opened: \(design.framework), \(design.units.count) unit(s), "
                        + "\(design.componentsToWrite.count) to write",
                    since: started
                )
                stage = .review
            }
        }
    }

    /// Create it. For a native project that is the scaffold itself; for an **application** it is the
    /// pipeline the reviewed composition earns: apply the design to the library, scaffold the
    /// application with the spec that was approved, fill it from that spec, and execute the fill.
    private func create() {
        guard let root = resolvedRoot else { return }
        failure = nil
        // A creation is its own run: any report from the previous one is about a tree that is not
        // this one. The next scaffold says what *it* found, and the notice cannot outlive the attempt.
        designWarning = nil
        isCreating = true
        stage = .creating
        // A creation that did not come through the design phase is its own run; one that did keeps
        // the log the design already started, so the whole story reads in one place.
        if !isApplication { creationLog = [] }
        progress = "Scaffolding…"
        let spec = designSpec
        // The door the reviewed design came through, carried back with the spec it decided: the scaffold
        // records it as the decision behind the composition this run writes. `nil` (a design the core did
        // not name a door for) sends nothing, and the core records no decision rather than a guessed one.
        let designSource = designSource
        let libraryRoot = library
        // The platform the scaffold and the build both run for: the **composition's** chip, which is
        // the only board there is — a composition states its own. One rule, so the scaffold's recorded
        // targets and the build's module cannot disagree.
        let chip = Self.buildPlatform(designChip: design?.board.chip)
        let scaffoldPlatforms = chip.map { [$0] } ?? []
        // The decision, written down. Two binaries can disagree about this — a create run inside a
        // process launched before a fix was linked reads the old rule — and the only way to tell the
        // two apart from the logs is to state the inputs and what they resolved to. `nil` here with a
        // chip visible in the tree means the *build* is stale, not the rule.
        SpireBridge.logScaffold(Self.buildPlatformLogLine(designChip: design?.board.chip))
        // The goal the fill is handed: the composition's own `justification`, which is exactly the
        // sentence the file states about itself — or, for a composition that justifies nothing, a plain
        // instruction rather than an empty string: the fill is told *why* this application exists, and
        // "nothing said" is not a reason.
        let goal = loadedGoal ?? "Fill the composition the reviewed design states."
        Task {
            // **The design reaches the library first.** A stub the design asked for has to exist — with
            // its manifest, so the application's `REQUIRES` resolves — before the application's tree is
            // written. A library that could not take a component is reported, not swallowed: the
            // application would otherwise be scaffolded against a component nobody has.
            if let spec, let libraryRoot, !libraryRoot.isEmpty {
                let started = await MainActor.run { open("Applying the design to the library…") }
                let (result, error) = await bridge.applyDesignedComponents(
                    libraryRoot: libraryRoot,
                    application: spec
                )
                if let error {
                    await MainActor.run {
                        finish("Library refused the design: \(error)", since: started, kind: .failed)
                        failure = error
                        isCreating = false
                        stage = .review
                    }
                    return
                }
                // **The design and the library disagree.** A component the design marks `existing` that
                // the library does not have comes back in `problems`, not `error`: the library
                // directory is written either way, and the scaffold that follows names the missing
                // component in the application's `REQUIRES` — so what *would* fail is the build,
                // minutes later, on a raw CMake line that never mentions the design. The answer was in
                // hand before a file was written, so the sheet stops on it here instead.
                let problems = (result?["problems"] as? [String]) ?? []
                if let disagreement = Self.designLibraryDisagreement(problems) {
                    await MainActor.run {
                        progress = nil
                        finish(
                            "The library and the design disagree: \(problems.count) problem(s)",
                            since: started,
                            kind: .failed
                        )
                        failure = disagreement
                        isCreating = false
                        stage = .review
                    }
                    return
                }
                await MainActor.run {
                    finish("Library: \(addedSummary(result))", since: started)
                    if let next = result?["next"] as? String { progress = next }
                }
            }

            // The structure routes everything: the config file, the build module and the build-system
            // label all follow from the key the row carried. The language never reaches an ESP-IDF
            // project — both types are "ESP-IDF", neither is "C++" — so "cpp" says what its files
            // are, not what decides anything.
            let scaffoldStarted = await MainActor.run { open("Scaffolding…") }
            let error = await bridge.scaffoldProject(
                buildSystem: "cpp",
                projectName: trimmedName,
                root: root,
                platforms: scaffoldPlatforms,
                structure: structure,
                embeddedRoot: libraryRoot,
                application: spec,
                designSource: designSource
            )
            if let error {
                await MainActor.run {
                    finish("Scaffold failed: \(error)", since: scaffoldStarted, kind: .failed)
                    failure = error
                    isCreating = false
                    stage = spec == nil ? .form : .review
                }
                return
            }
            await MainActor.run {
                finish("Scaffolded", since: scaffoldStarted)
                // **The core's own report, when the tree it wrote already stated a design.** Not a
                // failure: the tree's design is the one that decides — a design changes by editing
                // `composition.spire` — and every step below reads that same one, which is exactly
                // what keeps the tree's `REQUIRES`, its record and its composition from disagreeing.
                // So the run carries on, nothing is undone and nothing is re-run. What it is *not* is
                // silent: the review step showed the decomposition the core just dropped, and a person
                // handed a project built from a design they did not approve has been told the wrong
                // thing about their own project. The wording is the core's, shown verbatim, because
                // the rule is the core's.
                if let warning = bridge.scaffoldSpec?.designWarning {
                    designWarning = warning
                    appendLogLine(
                        "This project already states its design in composition.spire — the design "
                            + "just reviewed was not applied",
                        kind: .phase
                    )
                }
            }

            // The **fill**: the model writes the composition into the tree that now exists, told the
            // decomposition, the framework and the components' own headers. Skipped when there is no
            // design to fill from — an application scaffolded without one is a blank `app_main` on
            // purpose, and filling it would be inventing the design the wizard did not ask for.
            if spec != nil, let scaffold = bridge.scaffoldSpec {
                let fillStarted = await MainActor.run { open("Filling the composition…") }
                guard let plan = await bridge.fillProject(
                    goal: goal,
                    root: root,
                    spec: scaffold,
                    libraryRoot: libraryRoot
                ) else {
                    // The tree exists and is valid; what is missing is the composition. Saying so and
                    // *staying* is the honest end: the project is on disk, opening it as if it were
                    // finished would hide the one fact worth knowing.
                    await MainActor.run {
                        progress = nil
                        finish(
                            "The fill returned no plan — the composition is unwritten",
                            since: fillStarted,
                            kind: .failed
                        )
                        failure = "The tree is scaffolded, but the fill returned no plan — its composition "
                            + "is unwritten. The project is on disk; open it when the model is available."
                        isCreating = false
                    }
                    return
                }
                // The plan's own `Build` step is the one step the sheet does not take from the model.
                // The build directory does not exist until the build at the end of `create` makes it,
                // so running the step here fails on a tree that is otherwise perfect — a `✗` in the
                // log for work that has not happened yet. It is the same build, run later, on
                // something to run it on.
                let (steps, deferredBuilds) = Self.writableSteps(from: plan.steps)
                await MainActor.run {
                    finish("Filled: \(plan.steps.count) step(s) planned", since: fillStarted)
                    if deferredBuilds > 0 {
                        appendLogLine(
                            "Deferring \(deferredBuilds) build step(s) to the build at the end",
                            kind: .phase
                        )
                    }
                }
                let writeStarted = await MainActor.run { open("Writing \(steps.count) step(s)…") }
                let results = await bridge.executeCreationPlan(rootDir: root, steps: steps)
                let written = results.filter { $0.success }.count
                await MainActor.run {
                    finish("\(written) of \(results.count) steps written", since: writeStarted)
                    // One line per step, which is the visible answer to "did it do anything?" — the
                    // question a silent success leaves open.
                    for step in results {
                        appendLogLine(
                            "\(step.success ? "✓" : "✗") \(step.message)",
                            kind: step.success ? .ok : .failed
                        )
                    }
                }

                // **Did the composition land?** The fill is a model's answer, and a model can answer
                // with a *plausible* application instead of the reviewed one — a live run wrote one flat
                // FreeRTOS loop and its own sensor classes. That **compiles**, so nothing else catches
                // it: the check is structural, and a gap stops the pipeline here rather than building,
                // dismissing, and handing over an application nobody designed.
                if let spec {
                    let verifyStarted = await MainActor.run { open("Checking the tree against the design…") }
                    // The name the scaffold was handed travels with the check: the core files the design's
                    // decision under *that*, and a fixed location means the folder is not the name.
                    let (gaps, error) = await bridge.verifyComposition(
                        root: root,
                        application: spec,
                        projectName: trimmedName
                    )
                    if let error {
                        await MainActor.run {
                            progress = nil
                            finish("Could not check the tree: \(error)", since: verifyStarted, kind: .failed)
                            failure = "The tree was filled, but it could not be checked against the "
                                + "design: \(error)"
                            isCreating = false
                            stage = .review
                        }
                        return
                    }
                    if !gaps.isEmpty {
                        await MainActor.run {
                            progress = nil
                            finish(
                                "Not the reviewed composition: \(gaps.count) gap(s)",
                                since: verifyStarted,
                                kind: .failed
                            )
                            failure = "The tree was filled, but not with the reviewed composition:\n• "
                                + gaps.joined(separator: "\n• ")
                                + "\n\nThe project is on disk. Write `main/` yourself, or take the project "
                                + "somewhere nothing has been written yet and create it again — a second "
                                + "fill over this one would add to it rather than replace it."
                            isCreating = false
                            stage = .review
                        }
                        return
                    }
                    await MainActor.run { finish("Composition matches the design", since: verifyStarted) }
                }
                // **The managed dependencies, settled now that they can be.** The scaffold pinned the
                // board's BSP before the composition existed; a composition that reaches for no board
                // support — a sensor-only app whose display and touch are still stubs — would otherwise
                // build the board's whole peripheral stack and dead-strip every byte of it. The
                // composition is written, so the pin is answered from it, and the first build is the
                // framework and the library rather than that stack.
                if let spec {
                    let depsStarted = await MainActor.run { open("Settling the managed dependencies…") }
                    let (dependencies, error) = await bridge.finalizeApplicationManifest(
                        root: root,
                        application: spec
                    )
                    if let error {
                        await MainActor.run {
                            progress = nil
                            finish(
                                "Could not settle the dependencies: \(error)",
                                since: depsStarted,
                                kind: .failed
                            )
                            failure = "The tree was filled, but its managed dependencies could not be "
                                + "settled: \(error)"
                            isCreating = false
                            stage = .review
                        }
                        return
                    }
                    await MainActor.run {
                        finish(
                            dependencies.isEmpty
                                ? "Managed dependencies: none — nothing beyond the framework is pulled"
                                : "Managed dependencies: " + dependencies.joined(separator: ", "),
                            since: depsStarted
                        )
                        // The note the first build shows is written from *this* answer, not the
                        // scaffold's guess: a build that pinned nothing managed is the framework alone,
                        // and saying "this board's BSP" about it would be wrong.
                        firstBuildNote = Self.firstBuildNote(dependencies: dependencies)
                    }
                }
                // And it is **built**, where this machine can. The loop's product claim is that a
                // designed, applied, scaffolded, filled application builds; a person who is handed a
                // tree nobody compiled has been handed a question, not an application. The verify is
                // the caller's — it owns the toolchain — which is why it happens here and not in the
                // core.
                await buildAndRepair(root: root, spec: scaffold)
            }

            await MainActor.run {
                isCreating = false
                // **A build that failed keeps the sheet.** [`buildAndRepair`] documents that the sheet
                // stays with a project that does not build, and the failure it wrote is the whole point
                // of that — dismissing here discarded the message the instant it was written. That is
                // how a run whose build failed "produced errors" nobody got to read: the tree was on
                // disk, the sheet closed itself, and the one text that named the cause went with it.
                // `failure` is set only on the build's failure paths, so a nil here is a real build.
                guard Self.canCloseAfterBuild(failure: failure) else { return }
                dismiss()
                // A project that was just created is a project the user wants to be in.
                Task { await bridge.openProject(root: root) }
            }
        }
    }

    /// `2 added, 3 already there` — what applying the design did to the library.
    private func addedSummary(_ result: [String: Any]?) -> String {
        let added = (result?["added"] as? [[String: Any]])?.count ?? 0
        let present = (result?["present"] as? [Any])?.count ?? 0
        let errors = (result?["errors"] as? [[String: Any]])?.count ?? 0
        var text = "\(added) added, \(present) already there"
        if errors > 0 { text += ", \(errors) refused" }
        return text
    }

    /// Build the application, and put a failing build **back to the model** — twice at most.
    ///
    /// The build goes through the app's own build path, so it is the same build the dashboard runs,
    /// routed to the same module by the board the design named. The repair is the core's
    /// (`createProject/RepairFromBuild`): the compiler's own lines in, whole-file rewrites out, guarded
    /// by the scaffold's fill roots — and those rewrites are executed by the same `ExecutePlan` every
    /// other step goes through, so the structural guard applies to them too.
    ///
    /// Two passes, because errors cascade: a syntax error hides every type error in the file it broke, so
    /// the first pass fixes what the compiler could see and the second fixes what it could see after
    /// that. A pass that proposes nothing ends the loop, because asking the same question about the same
    /// log is a loop with no exit. What is left over is reported and the sheet **stays** — a project that
    /// does not build is a fact its owner needs, not a detail to discover later.
    private func buildAndRepair(root: String, spec: ScaffoldSpec) async {
        // The platform the **composition** names — see [`buildPlatform`]. No platform sends a
        // `CMakeLists.txt` tree to the CMake module (`cmake --build build`) instead of the ESP-IDF one
        // (`idf.py build`), which is the wrong command for a tree that has never been configured.
        let platform = Self.buildPlatform(designChip: design?.board.chip)
        let service = bridge.makeBuildService()
        lastBuildLogAt = nil

        // **The build is watched.** A first build compiles the ESP-IDF framework — and whatever the
        // finalized manifest pinned with it — from source, and a sheet whose only word for those
        // minutes is "Building…" is indistinguishable from one that has hung. This is the same live
        // stream the dashboard's Build panel consumes; it is started here and stopped before this
        // returns, so the dashboard is never left competing for build notifications with a pipeline
        // that has already finished.
        await service.startEventConsumer { lines in
            guard let last = lines.last(where: {
                !$0.line.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            }) else { return }
            Task { @MainActor in
                let bounded = Self.shortBuildLine(last.line)
                liveBuildLine = bounded
                // The build's own lines go in the log too, thinned: the pinned line above is the
                // unthinned "right now", and this is the sample that leaves the phases legible.
                appendBuildLine(bounded)
            }
        }
        await runBuildPasses(root: root, spec: spec, platform: platform, service: service)
        await service.stopEventConsumer()
        await MainActor.run {
            liveBuildLine = nil
            firstBuild = false
            firstBuildNote = nil
        }
    }

    /// The build/repair loop itself, split from [`buildAndRepair`] so the event consumer that feeds
    /// the live line is started before the first build and stopped after the last. A `defer` cannot
    /// await, and a consumer outliving the pipeline would steal the dashboard's build events.
    private func runBuildPasses(root: String, spec: ScaffoldSpec, platform: String?, service: BuildService) async {
        // The last failed build's own text, kept past the loop so the give-up path can carry it to the
        // log: the sheet's copy of it is capped, and the log is where the whole thing goes.
        var lastBuildOutput = ""
        for pass in 0...2 {
            let started = await MainActor.run {
                // The note about *why* the build is slow is shown only for the build that pays for
                // it; cleared as soon as the build returns.
                firstBuild = pass == 0
                return open(pass == 0 ? "Building…" : "Building after repair \(pass)…")
            }
            let result = try? await service.runTool(
                "build_build",
                path: root,
                language: "cpp",
                platform: platform
            )
            await MainActor.run { firstBuild = false }
            let output = result?.output ?? ""
            // What the toolchain actually said, preferring its output over the runner's summary — the
            // same choice the repair gets a few lines down.
            lastBuildOutput = output.isEmpty ? (result?.error ?? "") : output
            if result?.success == true {
                await MainActor.run {
                    let done = pass == 0 ? "Built ✓" : "Built ✓ after \(pass) repair pass(es)"
                    finish(done, since: started)
                    appendLogLine("built: \(result?.command ?? "build_build")")
                    progress = done
                }
                return
            }

            // The build failed. `output` is the compiler's own text, and the repair wants all of it.
            await MainActor.run { finish("Build failed", since: started, kind: .failed) }
            let repairStarted = await MainActor.run { open("Repairing from the build's errors…") }
            let (repair, error) = await bridge.repairProject(
                root: root,
                diagnostics: output.isEmpty ? (result?.error ?? "") : output,
                spec: spec
            )
            guard let repair else {
                await MainActor.run {
                    finish(
                        "The repair could not run: \(error ?? "unknown")",
                        since: repairStarted,
                        kind: .failed
                    )
                    failBuild(
                        "The project is created but does not build, and the repair could not run: "
                            + (error ?? "unknown")
                            + (BuildEnvironmentHint.forFailure(output: output, error: error)
                                .map { "\n\n\($0)" } ?? ""),
                        output: output
                    )
                }
                return
            }
            await MainActor.run {
                finish("Repair \(pass + 1): \(repair.summary)", since: repairStarted)
            }
            guard repair.hasWork else {
                await MainActor.run {
                    // **A build can fail before the compiler.** A manifest the component manager cannot
                    // resolve produces output with no `error:` line in it, so the repair finds nothing to
                    // rewrite — correctly. The old message ("the compiler's errors are in files this
                    // repair may not rewrite") then named a cause and printed nothing, which is how one
                    // stray comma in a BSP name hid every defect in `main/` behind "nothing to repair".
                    // With no diagnostic to blame, the build's own output is what to show.
                    let why: String
                    if repair.diagnostics == 0 {
                        let said = output.isEmpty ? (result?.error ?? "no output") : output
                        why = "The project is created but does not build, and it failed before the "
                            + "compiler — the build's own output is:\n\n\(said.suffix(2000))"
                    } else {
                        why = "The project is created but does not build — the compiler's errors are in "
                            + "files this repair may not rewrite (the scaffold's own, or the library's). "
                            + repair.unrepaired.prefix(3).joined(separator: "\n")
                    }
                    failBuild(
                        why
                            + (BuildEnvironmentHint.forFailure(output: output, error: result?.error)
                                .map { "\n\n\($0)" } ?? ""),
                        output: output
                    )
                }
                return
            }
            let applied = await bridge.executeCreationPlan(rootDir: root, steps: repair.steps)
            let written = applied.filter { $0.success }.count
            await MainActor.run {
                appendLogLine("Repair \(pass + 1): \(written) of \(applied.count) rewrites written")
            }
        }

        await MainActor.run {
            appendLogLine("Still does not build after two repair passes", kind: .failed)
            failBuild(
                "The project is created but still does not build after two repair passes. Its "
                    + "errors are on the dashboard, where the reviewed fix flow can take them.",
                output: lastBuildOutput
            )
        }
    }

    /// Set the failure the sheet shows **and** write it where it outlives the sheet.
    ///
    /// The two have different lifetimes and both matter: `failure` lives exactly as long as the sheet,
    /// and the log does not. A build that fails on this machine's own environment — no ESP-IDF in it,
    /// so `idf.py` is not there to run — is what makes the difference plain: the message is the only
    /// thing that names the fix, and it is often read *after* the run, out of the log. Every build
    /// failure goes through here, so no path can set the message and skip the record.
    private func failBuild(_ message: String, output: String = "") {
        progress = nil
        failure = message
        isCreating = false
        SpireBridge.logScaffold(Self.buildFailureLogLine(message: message, buildOutput: output))
    }

    /// The scaffold-log entry for a failed build: the sheet's message, then the build's own text.
    ///
    /// Both, because they answer different questions — *what happened*, in the message (with the
    /// environment hint when the failure is the app's own environment), and *what the toolchain
    /// actually said*, in the output, which only some failures carry in their message. Capped,
    /// because a first ESP-IDF build can fail with thousands of lines and this file is read by a
    /// person.
    static func buildFailureLogLine(message: String, buildOutput: String = "") -> String {
        var line = "createProject/Build FAILED: \(message)"
        let output = buildOutput.trimmingCharacters(in: .whitespacesAndNewlines)
        if !output.isEmpty {
            line += "\n  build output (last 4000 chars):\n\(output.suffix(4000))"
        }
        return line
    }

    /// Whether the sheet may close itself once the build/repair loop has finished.
    ///
    /// Only a build that **succeeded** hands the person over to the dashboard. A failure sets
    /// [`failure`], and the contract [`buildAndRepair`] documents is that a project which does not
    /// build stays in front of its owner — closing there is how the one message naming the cause got
    /// thrown away the moment it was written.
    static func canCloseAfterBuild(failure: String?) -> Bool {
        failure == nil
    }

    /// The chip both the scaffold and the build run for: the **composition's**.
    ///
    /// The composition is the authority and it is the only one there is: it states its own board, so
    /// there is no form picker to fall back to. A chip it does not name is no chip at all — and no
    /// platform routes a `CMakeLists.txt` tree to the CMake module (`cmake --build build`) rather than
    /// the ESP-IDF one (`idf.py build`), the wrong command for a tree that has never been configured,
    /// which is how a real ESP-IDF project failed with "`build` is not a directory".
    ///
    /// `nil` when the composition names no chip — a host build, which is what a scaffold without a
    /// board means.
    ///
    /// Not `private`: the rule is pure and it is pinned by a test.
    static func buildPlatform(designChip: String?) -> String? {
        let chip = designChip ?? ""
        return chip.isEmpty ? nil : chip
    }

    /// The one-line record of the platform decision, for `spire-scaffold.log`: the input and what it
    /// resolved to.
    ///
    /// It exists because a create run can happen inside a process launched *before* a fix was linked,
    /// and the only thing that tells that apart from a broken rule is the input written down. A line
    /// reading `design.chip=nil -> nil` for a composition whose tree names a chip means the binary is
    /// stale, not that [`buildPlatform`] chose wrong.
    ///
    /// Not `private`: the line is a pure function of the chip and it is pinned by a test.
    static func buildPlatformLogLine(designChip: String?) -> String {
        let chip = buildPlatform(designChip: designChip)
        let platforms = chip.map { [$0] } ?? []
        return "CreateProjectSheet.create() platform: design.chip=\(designChip ?? "nil") "
            + "-> \(chip ?? "nil") platforms=\(platforms)"
    }

    /// **The design and the library disagree**, as the sheet states it — or `nil` when they agree.
    ///
    /// `idf_apply_design` reports a component the design marks `existing` that the library does not have
    /// in `problems`, not `error`: it still writes the components it *can* write, and the scaffold that
    /// follows names the missing one in the application's `REQUIRES`. So what would fail is the build, a
    /// minute later, on `Failed to resolve component 'moving_average' required by component 'main'` — a
    /// symptom that names neither the design nor the fix. The core's own words are the actionable half
    /// ("the design says the library already has `moving_average` and it does not — add it … or design
    /// it out"), so they are kept, and the run stops before a file is written.
    ///
    /// Not `private`: the rule is pure and it is pinned by a test.
    static func designLibraryDisagreement(_ problems: [String]) -> String? {
        guard !problems.isEmpty else { return nil }
        return "The reviewed design and the component library disagree:\n• "
            + problems.joined(separator: "\n• ")
            + "\n\nFix the composition or the library and create it again — an application scaffolded "
            + "against a component nobody has cannot build."
    }

    /// Split the fill's plan into the steps the sheet writes and the build steps it defers.
    ///
    /// The model tends to end its plan with a `Build` step, and that is the one step the sheet does
    /// not take from it: the build directory does not exist until the build at the end of `create`
    /// makes it, so running the step early fails on a tree that is otherwise perfect — a `✗` in the
    /// log for work that has not happened yet. The deferred count lets the log say so rather than
    /// dropping a step in silence.
    ///
    /// Not `private`: the rule is pure and it is pinned by a test.
    static func writableSteps(from steps: [CreationStep]) -> (writes: [CreationStep], deferredBuilds: Int) {
        let writes = steps.filter { $0.stepType != .build }
        return (writes, steps.count - writes.count)
    }

    /// One build line, bounded to something a caption can hold. Compiler lines are long — a
    /// managed-component path, an error, and the code context — and the caption shows the tail.
    /// Bounding it is about not holding a megabyte of log in view state, not about what is shown.
    /// Not `private`: the bound is a pure rule of the string, and it is pinned by a test.
    static func shortBuildLine(_ line: String) -> String {
        let trimmed = line.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.count <= 160 ? trimmed : "…" + String(trimmed.suffix(159))
    }

    /// `0.4s`, `12s`, `1m 15s` — how long a phase took.
    ///
    /// Sub-ten-second phases keep a decimal, because the phases worth telling apart here are a *fast*
    /// one (the scaffold) and a slow one (a build), and `0s` for a scaffold that did happen reads as
    /// "nothing happened". Nothing is rounded down to zero: the smallest answer is `0.0s`.
    static func durationText(_ seconds: TimeInterval) -> String {
        let whole = Int(max(0, seconds).rounded())
        if whole < 10 { return String(format: "%.1fs", max(0, seconds)) }
        if whole < 60 { return "\(whole)s" }
        let minutes = whole / 60
        let remainder = whole % 60
        return remainder == 0 ? "\(minutes)m" : "\(minutes)m \(remainder)s"
    }

    /// `14:09:37` — the wall-clock stamp a log line carries.
    ///
    /// Fixed and locale-independent, because a log is read next to other logs (and next to the file
    /// log), and built per call rather than from a shared formatter, because a creation writes a
    /// handful of lines and a shared `DateFormatter` is not safe to use from several actors.
    static func logStamp(_ date: Date, timeZone: TimeZone = .current) -> String {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.dateFormat = "HH:mm:ss"
        formatter.timeZone = timeZone
        return formatter.string(from: date)
    }

    /// Why the first build is slow, said in terms of what the finalized manifest actually pinned.
    ///
    /// It used to be one sentence about "the ESP-IDF framework and this board's BSP", which was true
    /// of the scaffold's guess and is not true of every composition: a sensor-only application whose
    /// display and touch are still stubs pins **nothing** managed once the manifest is settled, and
    /// its first build is the framework alone. Naming a BSP that build never pulled is the kind of
    /// note a person stops believing. The dependency list is the answer, so the note is a function of
    /// it — and a pure one, so it is pinned by a test.
    static func firstBuildNote(dependencies: [String]) -> String {
        if dependencies.isEmpty {
            return "A first build compiles the ESP-IDF framework from source, so it can take a minute "
                + "or two. Later builds reuse that work and finish in seconds."
        }
        return "A first build compiles the ESP-IDF framework and the \(dependencies.count) managed "
            + "component\(dependencies.count == 1 ? "" : "s") this composition names — a board's BSP "
            + "brings its whole peripheral stack with it — from source, so it can take a few minutes. "
            + "Later builds reuse that work and finish in seconds."
    }
}
