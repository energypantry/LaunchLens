import AppKit
import SwiftUI

struct Job: Codable, Identifiable {
  let label, scope, path, executable, script, zh, en, state, missing, fingerprint: String
  let pid, created, runs, interval, memory: Int?
  let cpu: Double?
  let last: Int?
  let keep, at_load, loaded, disabled, manageable: Bool
  let log: String?
  var calendar: Dates?
  enum Dates: Codable {
    case list([[String: Int]])
    init(from decoder: Decoder) throws {
      let v = try decoder.singleValueContainer()
      if let one = try? v.decode([String: Int].self) {
        self = .list([one])
      } else {
        self = .list((try? v.decode([[String: Int]].self)) ?? [])
      }
    }
    func encode(to encoder: Encoder) throws {
      if case .list(let x) = self {
        var c = encoder.singleValueContainer()
        try c.encode(x)
      }
    }
  }
  var id: String { scope + ":" + label }
  var broken: Bool {
    scope != "archive" && (!missing.isEmpty || state == "failed" || state == "unknown")
  }
  var icon: String {
    let key = label.lowercased()
    if broken { return "exclamationmark.triangle.fill" }
    if scope == "archive" { return "archivebox.fill" }
    if key.contains("backup") { return "externaldrive.fill" }
    if key.contains("tunnel") || executable == "ssh" { return "network" }
    if key.contains("update") { return "arrow.down.circle.fill" }
    if key.contains("audio") || key.contains("dictation") { return "waveform" }
    if key.contains("cloud") { return "cloud.fill" }
    if key.contains("agent") || key.contains("helper") { return "puzzlepiece.extension.fill" }
    if key.contains("git") { return "point.3.connected.trianglepath.dotted" }
    if key.contains("monitor") { return "chart.bar.fill" }
    if executable.hasPrefix("python") { return "chevron.left.forwardslash.chevron.right" }
    if executable == "node" { return "hexagon.fill" }
    if executable == "caffeinate" { return "cup.and.saucer.fill" }
    return "terminal.fill"
  }
  var tint: Color {
    if broken { return .orange }
    if scope == "archive" { return .secondary }
    if executable.hasPrefix("python") { return .indigo }
    if executable == "node" { return .teal }
    return .blue
  }
}
struct Scan: Decodable {
  let items: [Job]
  let skipped: Int
}
struct TextPair: Codable {
  let zh: String
  let en: String
}
struct Selection: Identifiable {
  let job: Job
  let op: String
  var id: String { job.id + op }
}
enum Grouping: String, CaseIterable {
  case all, issues, running, waiting, stopped, mine, other, archive
  var icon: String {
    switch self {
    case .all: return "square.grid.2x2"
    case .issues: return "exclamationmark.triangle"
    case .running: return "play.circle"
    case .waiting: return "clock"
    case .stopped: return "pause.circle"
    case .mine: return "person"
    case .other: return "lock"
    case .archive: return "archivebox"
    }
  }
  func contains(_ j: Job) -> Bool {
    if j.scope == "archive" { return self == .archive }
    switch self {
    case .all: return true
    case .issues: return j.broken
    case .running: return j.pid != nil
    case .waiting: return j.state == "waiting"
    case .stopped: return ["unloaded", "disabled"].contains(j.state)
    case .mine: return j.manageable
    case .other: return !j.manageable
    case .archive: return false
    }
  }
}
enum ToolError: Error { case message(String) }
enum Tools {
  static var engine: URL {
    Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/launchlens")
  }
  static func run(_ url: URL, _ args: [String], input: Data? = nil, limit: Double = 30) throws
    -> Data
  {
    let p = Process()
    let out = Pipe()
    let err = Pipe()
    p.executableURL = url
    p.arguments = args
    p.standardOutput = out
    p.standardError = err
    p.currentDirectoryURL = FileManager.default.homeDirectoryForCurrentUser
    let pipe = Pipe()
    p.standardInput = pipe
    try p.run()
    let timeout = DispatchWorkItem { if p.isRunning { p.terminate() } }
    DispatchQueue.global().asyncAfter(deadline: .now() + limit, execute: timeout)
    defer { timeout.cancel() }
    if let payload = input { try? pipe.fileHandleForWriting.write(contentsOf: payload) }
    try? pipe.fileHandleForWriting.close()
    let data = out.fileHandleForReading.readDataToEndOfFile()
    p.waitUntilExit()
    if p.terminationStatus != 0 {
      let msg = String(decoding: err.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
      throw ToolError.message(msg.trimmingCharacters(in: .whitespacesAndNewlines))
    }
    return data
  }
  static func scan(_ mode: String) throws -> Scan {
    try JSONDecoder().decode(
      Scan.self, from: run(engine, [mode], limit: mode == "registrations" ? 60 : 25))
  }
  static func manage(_ request: Selection) throws {
    let j = request.job
    var fields: [String: Any] = [
      "label": j.label, "action": request.op, "fingerprint": j.fingerprint, "loaded": j.loaded,
      "disabled": j.disabled,
    ]
    if let pid = j.pid { fields["pid"] = pid }
    _ = try run(engine, ["manage"], input: JSONSerialization.data(withJSONObject: fields))
  }
  static var codex: URL? {
    let apps = ["/Applications/ChatGPT.app", "/Applications/Codex.app"].map {
      $0 + "/Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex"
    }
    return (apps + ["/opt/homebrew/bin/codex", "/usr/local/bin/codex"]).first {
      FileManager.default.isExecutableFile(atPath: $0)
    }.map { URL(fileURLWithPath: $0) }
  }
  static func diagnose(_ text: String) throws -> String {
    guard let cli = codex else { throw ToolError.message("codex") }
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(
      at: dir, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
    defer { try? FileManager.default.removeItem(at: dir) }
    let result = dir.appendingPathComponent("result.txt")
    let p = Process()
    p.executableURL = cli
    p.currentDirectoryURL = dir
    p.arguments = [
      "exec", "--skip-git-repo-check", "--ephemeral", "--ignore-user-config", "--sandbox",
      "read-only", "-C", dir.path, "-o", result.path, "-",
    ]
    p.standardError = FileHandle.nullDevice
    p.standardOutput = FileHandle.nullDevice
    let pipe = Pipe()
    p.standardInput = pipe
    try p.run()
    let timeout = DispatchWorkItem { if p.isRunning { p.terminate() } }
    DispatchQueue.global().asyncAfter(deadline: .now() + 120, execute: timeout)
    defer { timeout.cancel() }
    try? pipe.fileHandleForWriting.write(contentsOf: Data(text.utf8))
    try? pipe.fileHandleForWriting.close()
    p.waitUntilExit()
    guard p.terminationStatus == 0, let answer = try? String(contentsOf: result, encoding: .utf8),
      !answer.isEmpty
    else { throw ToolError.message("codex") }
    return answer
  }
}
@MainActor final class Store: ObservableObject {
  @Published var english =
    UserDefaults.standard.object(forKey: "English") as? Bool
    ?? !(Locale.preferredLanguages.first?.hasPrefix("zh") ?? true)
  { didSet { UserDefaults.standard.set(english, forKey: "English") } }
  @Published var jobs: [Job] = []
  @Published var extras: [Job] = []
  @Published var filter = Grouping.all
  @Published var query = ""
  @Published var selected = ""
  @Published var busy = false
  @Published var message = ""
  @Published var skipped = 0
  @Published var updated: Date?
  @Published var sheet: Selection?
  @Published var aliases: [String: String] =
    UserDefaults.standard.dictionary(forKey: "aliases") as? [String: String] ?? [:]
  let names: [String: TextPair]
  init() {
    let file = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(
      "Library/Application Support/LaunchLens/Descriptions.json")
    names =
      (try? JSONDecoder().decode([String: TextPair].self, from: Data(contentsOf: file))) ?? [:]
  }
  func t(_ zh: String, _ en: String) -> String { english ? en : zh }
  var all: [Job] {
    let ids = Set(jobs.map { $0.label })
    return jobs + extras.filter { !ids.contains($0.label) }
  }
  func name(_ j: Job) -> String { aliases[j.id] ?? j.executable }
  func explain(_ j: Job) -> String {
    let n = names[j.label]
    return t(n?.zh ?? j.zh, n?.en ?? j.en)
  }
  func title(_ f: Grouping) -> String {
    switch f {
    case .all: return t("全部任务", "All services")
    case .issues: return t("需要关注", "Needs attention")
    case .running: return t("正在运行", "Running")
    case .waiting: return t("等待执行", "Waiting")
    case .stopped: return t("未启动", "Inactive")
    case .mine: return t("可管理", "Manageable")
    case .other: return t("仅查看", "View only")
    case .archive: return t("已归档", "Archived")
    }
  }
  func status(_ j: Job) -> String {
    switch j.state {
    case "running": return t("运行中", "Running")
    case "failed": return t("上次失败", "Failed")
    case "missing": return t("缺文件", "Missing file")
    case "disabled": return t("已停用", "Disabled")
    case "unloaded": return t("未加载", "Unloaded")
    case "waiting": return t("等待中", "Waiting")
    case "archive": return t("已归档", "Archived")
    case "registered": return t("已登记", "Registered")
    default: return t("状态未知", "Unknown")
    }
  }
  func timing(_ j: Job) -> String {
    if let n = j.interval {
      return n % 60 == 0 ? t("每 \(n/60) 分钟", "Every \(n/60) min") : t("每 \(n) 秒", "Every \(n) sec")
    }
    if case .list(let ds) = j.calendar, !ds.isEmpty {
      return ds.map { d in
        let day =
          d["Weekday"].map { w in
            (english
              ? ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
              : ["周日", "周一", "周二", "周三", "周四", "周五", "周六"])[max(0, w % 7)] + " "
          } ?? ""
        let date = d["Day"].map { t("每月 \($0) 日 ", "Day \($0) ") } ?? ""
        return day + date + (d["Hour"].map { String(format: "%02d", $0) } ?? "*") + ":"
          + (d["Minute"].map { String(format: "%02d", $0) } ?? "*")
      }.joined(separator: "  ")
    }
    if j.scope == "registered" { return t("由应用管理", "Managed by app") }
    if j.keep { return t("保持运行或按条件恢复", "Keep alive / conditional") }
    return j.at_load ? t("加载时执行", "On load") : t("按需或其他触发", "On demand or other trigger")
  }
  var visible: [Job] {
    all.filter { j in
      filter.contains(j)
        && (query.isEmpty
          || [name(j), j.label, j.executable, j.script, explain(j), j.path].joined(separator: " ")
            .localizedCaseInsensitiveContains(query))
    }
    .sorted { a, b in
      if a.broken != b.broken { return a.broken }
      return (a.executable.lowercased(), a.label) < (b.executable.lowercased(), b.label)
    }
  }
  var current: Job? {
    let items = visible
    return items.first { $0.id == selected } ?? items.first
  }
  func refresh(extra: Bool = false) {
    guard !busy else { return }
    busy = true
    Task {
      defer { busy = false }
      do {
        let result = try await Task.detached { try Tools.scan(extra ? "registrations" : "scan") }
          .value
        if extra {
          var seen = Set<String>()
          extras = result.items.filter { seen.insert($0.label).inserted }
          message = t(
            "已核对 App 登记；仅登记项不代表已运行。",
            "App registrations checked. Registration does not imply execution.")
        } else {
          jobs = result.items
          skipped = result.skipped
          updated = Date()
        }
      } catch {
        message =
          extra
          ? t(
            "未读取附加登记。基础列表仍可用。",
            "Could not read extra registrations. Standard scan remains available.")
          : t("扫描未完成，请检查应用包或重试。", "Scan failed. Check the app bundle or retry.")
      }
    }
  }
  func manage(_ sel: Selection) {
    guard !busy else { return }
    busy = true
    Task {
      do {
        try await Task.detached { try Tools.manage(sel) }.value
        message = t(
          "已处理。请核对最新状态；启动成功不代表任务执行成功。",
          "Request completed. Check the updated state; this does not confirm job success.")
        if sel.op == "archive" {
          filter = .archive
          query = ""
          selected = "archive:" + sel.job.label
        }
        if sel.op == "restore" {
          filter = .mine
          query = ""
          selected = "user:" + sel.job.label
        }
      } catch {
        var reason = ""
        if case ToolError.message(let e) = error { reason = e }
        switch reason {
        case "stale": message = t("任务刚发生变化。请刷新后重新确认。", "Job changed. Refresh and confirm again.")
        case "collision":
          message = t(
            "目标已存在或无法安全移动，没有覆盖文件。", "Destination conflict or unsafe move. Nothing overwritten.")
        case "protected":
          message = t("配置归属、权限或路径不符合要求，已拒绝操作。", "Ownership, permissions or path checks failed.")
        default:
          message =
            t("未能确认操作完成。请先复查状态，避免重复执行。", "Operation not confirmed. Recheck state before retrying.")
            + " [\(reason)]"
        }
      }
      busy = false
      refresh()
    }
  }
}
