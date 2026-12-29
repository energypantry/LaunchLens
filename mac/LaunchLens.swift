import AppKit
import SwiftUI

@main struct LaunchLensApp: App {
  @StateObject var model = Store()
  var body: some Scene {
    Window("LaunchLens", id: "main") {
      Dashboard(s: model).frame(minWidth: 1020, minHeight: 620)
        .environment(\.locale, Locale(identifier: model.english ? "en_US" : "zh_CN"))
    }.defaultSize(width: 1240, height: 780).windowStyle(.hiddenTitleBar)
  }
}
struct JobGlyph: View {
  let job: Job
  var size: CGFloat = 36
  var body: some View {
    Image(systemName: job.icon).font(.system(size: size * 0.47, weight: .medium))
      .foregroundStyle(job.tint).frame(width: size, height: size)
      .background(job.tint.opacity(0.12), in: RoundedRectangle(cornerRadius: size * 0.28))
  }
}
struct Badge: View {
  let item: Job
  let text: String
  var tint: Color {
    item.state == "running"
      ? Color(red: 0.08, green: 0.63, blue: 0.41)
      : (item.broken ? .orange : (item.state == "waiting" ? .blue : .secondary))
  }
  var body: some View {
    HStack(spacing: 5) {
      Circle().fill(tint).frame(width: 6, height: 6)
      Text(text).lineLimit(1).font(.system(size: 11, weight: .medium))
    }
    .padding(.horizontal, 9).padding(.vertical, 5).foregroundStyle(tint).background(
      tint.opacity(0.1), in: Capsule())
  }
}
struct Dashboard: View {
  @ObservedObject var s: Store
  @Environment(\.accessibilityReduceMotion) var reduced
  let timer = Timer.publish(every: 30, on: .main, in: .common).autoconnect()
  @AppStorage("auto") var auto = true
  func t(_ z: String, _ e: String) -> String { s.t(z, e) }
  var body: some View {
    HStack(spacing: 0) {
      sidebar.frame(width: 203).background(.regularMaterial)
      Divider()
      VStack(spacing: 0) {
        top
        Divider()
        if !s.message.isEmpty {
          HStack {
            Image(systemName: "info.circle")
            Text(s.message).font(.callout)
            Spacer()
            Button {
              s.message = ""
            } label: {
              Image(systemName: "xmark")
            }.buttonStyle(.plain)
          }
          .padding(12).background(Color.accentColor.opacity(0.09))
        }
        HStack(spacing: 0) {
          list
          Divider()
          if let j = s.current { Inspector(s: s, j: j).id(j.id).frame(width: 330) }
        }
      }.background(Color(nsColor: .windowBackgroundColor))
    }.onAppear { if s.updated == nil { s.refresh() } }
      .onReceive(timer) { _ in if auto && s.sheet == nil && NSApp.isActive { s.refresh() } }
      .sheet(item: $s.sheet) { choice in ActionSheet(s: s, sel: choice) }
  }
  var sidebar: some View {
    VStack(alignment: .leading, spacing: 4) {
      HStack(spacing: 7) {
        Image(nsImage: NSApplication.shared.applicationIconImage).resizable().frame(
          width: 40, height: 40)
        Text("LaunchLens").font(.system(size: 18, weight: .bold, design: .rounded))
      }
      .padding(.bottom, 17).padding(.top, 25)
      ForEach(Grouping.allCases, id: \.self) { f in
        if f == .all || f == .mine {
          Text(f == .all ? t("本机概览", "OVERVIEW") : t("管理范围", "ACCESS"))
            .font(.system(size: 11, weight: .semibold)).foregroundStyle(.secondary).padding(
              .leading, 10
            ).padding(.top, 12).padding(.bottom, 4)
        }
        Button {
          s.filter = f
          s.query = ""
          s.selected = ""
        } label: {
          HStack(spacing: 9) {
            Image(systemName: f.icon).frame(width: 18).foregroundStyle(
              f == .issues ? Color.orange : Color.accentColor)
            Text(s.title(f)).lineLimit(1)
            Spacer()
            Text(String(s.all.filter { f.contains($0) }.count)).font(
              .system(size: 12, weight: .medium)
            ).monospacedDigit().foregroundStyle(.secondary)
          }.font(.system(size: 13, weight: f == s.filter ? .semibold : .regular)).padding(
            .horizontal, 10
          ).frame(height: 34)
            .background(
              f == s.filter ? Color.accentColor.opacity(0.14) : .clear,
              in: RoundedRectangle(cornerRadius: 9)
            ).contentShape(Rectangle())
        }.buttonStyle(.plain)
      }
      Spacer()
      VStack(alignment: .leading, spacing: 13) {
        Button {
          s.refresh(extra: true)
        } label: {
          Label(t("读取 App 登记", "App registrations"), systemImage: "square.stack.3d.up")
        }.disabled(s.busy)
          .help(t("可选：可能需要在系统弹窗中验证身份。", "Optional. macOS may request authentication."))
        Button {
          settings()
        } label: {
          Label(t("系统登录项设置", "Login Items settings"), systemImage: "gearshape")
        }
        Divider()
        Picker("", selection: $s.english) {
          Text("中文").tag(false)
          Text("English").tag(true)
        }.labelsHidden().pickerStyle(.segmented)
      }.buttonStyle(.plain).padding(5)
    }.padding(.horizontal, 13).padding(.bottom, 15)
  }
  var top: some View {
    HStack(spacing: 12) {
      Text(s.title(s.filter)).font(.system(size: 21, weight: .bold))
      Text(String(s.visible.count)).foregroundStyle(.secondary).font(.title3)
      Spacer()
      HStack {
        Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
        TextField(t("搜索任务、脚本或用途", "Search services and scripts"), text: $s.query).textFieldStyle(
          .plain)
        if !s.query.isEmpty {
          Button {
            s.query = ""
          } label: {
            Image(systemName: "xmark.circle.fill")
          }.buttonStyle(.plain)
        }
      }.padding(8).frame(width: 238).background(
        Color.primary.opacity(0.055), in: RoundedRectangle(cornerRadius: 9))
      if s.busy {
        ProgressView().controlSize(.small).frame(width: 28)
      } else {
        Button {
          s.refresh()
        } label: {
          Image(systemName: "arrow.clockwise").frame(width: 20, height: 20)
        }.keyboardShortcut("r").help(t("刷新", "Refresh"))
      }
    }.padding(.horizontal, 22).padding(.vertical, 16)
  }
  var list: some View {
    let items = s.visible
    let active = s.current?.id
    return VStack(spacing: 0) {
      if items.isEmpty {
        Spacer()
        if s.busy {
          ProgressView(t("正在核对本机任务…", "Reading services…"))
        } else {
          ContentUnavailableView(
            t("没有符合条件的任务", "No matching services"), systemImage: "magnifyingglass",
            description: Text(t("试试其他筛选条件，或刷新列表。", "Try a different filter or refresh.")))
        }
        Spacer()
      } else {
        ScrollViewReader { proxy in
          ScrollView {
            LazyVStack(spacing: 4) {
              ForEach(items) { j in
                Button {
                  s.selected = j.id
                } label: {
                  HStack(spacing: 12) {
                    JobGlyph(job: j)
                    VStack(alignment: .leading, spacing: 5) {
                      HStack {
                        Text(s.name(j)).font(.system(size: 14, weight: .semibold)).lineLimit(1)
                        Spacer()
                        Badge(item: j, text: s.status(j))
                      }
                      Text(s.explain(j)).font(.system(size: 13)).lineLimit(2).fixedSize(
                        horizontal: false, vertical: true)
                      HStack(spacing: 6) {
                        Text(j.label).lineLimit(1).truncationMode(.middle)
                        Spacer(minLength: 0)
                        if let n = j.created {
                          Text(
                            Date(timeIntervalSince1970: Double(n)),
                            format: .dateTime.year().month(.twoDigits).day(.twoDigits))
                        }
                      }.font(.system(size: 11)).foregroundStyle(.secondary)
                    }
                  }.padding(12).contentShape(Rectangle()).background(
                    active == j.id ? Color.accentColor.opacity(0.105) : .clear,
                    in: RoundedRectangle(cornerRadius: 12)
                  )
                  .overlay(
                    RoundedRectangle(cornerRadius: 12).stroke(
                      active == j.id
                        ? Color.accentColor.opacity(0.38) : Color.secondary.opacity(0.12)))
                }.buttonStyle(.plain).id(j.id)
              }
            }.padding(12)
          }.onChange(of: s.filter) { _, _ in
            if let id = items.first?.id { proxy.scrollTo(id, anchor: .top) }
          }
        }
      }
      Divider()
      HStack {
        if let date = s.updated { Text(date, style: .time) }
        Text(t("跳过 \(s.skipped) 项", "\(s.skipped) skipped")).help(
          t("包括空配置、符号链接以及无法解析的文件。", "Includes placeholders, symlinks and unreadable items."))
        Spacer()
        Toggle(t("自动刷新 30 秒", "Refresh every 30s"), isOn: $auto).toggleStyle(.switch).controlSize(
          .mini)
      }.font(.caption).foregroundStyle(.secondary).padding(.vertical, 9).padding(.horizontal, 16)
    }.frame(maxWidth: .infinity).background(Color(nsColor: .textBackgroundColor))
  }
}
func settings() {
  if let url = URL(string: "x-apple.systempreferences:com.apple.LoginItems-Settings.extension") {
    NSWorkspace.shared.open(url)
  }
}
struct Inspector: View {
  @ObservedObject var s: Store
  let j: Job
  func t(_ z: String, _ e: String) -> String { s.t(z, e) }
  func meta(_ title: String, _ value: String) -> some View {
    HStack(alignment: .top) {
      Text(title).foregroundStyle(.secondary)
      Spacer(minLength: 12)
      Text(value).multilineTextAlignment(.trailing).textSelection(.enabled)
    }.font(.system(size: 12)).padding(.vertical, 2)
  }
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 14) {
        HStack {
          JobGlyph(job: j, size: 46)
          Spacer()
          Badge(item: j, text: s.status(j))
        }
        HStack {
          Text(s.name(j)).font(.title2.bold()).textSelection(.enabled)
          Button {
            s.sheet = Selection(job: j, op: "alias")
          } label: {
            Image(systemName: "pencil")
          }.buttonStyle(.plain).help(t("编辑本地别名", "Edit local alias"))
        }
        Text(s.explain(j)).font(.system(size: 14)).fixedSize(horizontal: false, vertical: true)
        if !j.missing.isEmpty {
          Label(t("找不到文件：", "Missing file: ") + j.missing, systemImage: "exclamationmark.triangle")
            .foregroundStyle(.orange).textSelection(.enabled)
        }
        Divider()
        VStack(spacing: 7) {
          meta(t("程序", "Program"), j.executable)
          if !j.script.isEmpty { meta(t("脚本", "Script"), j.script) }
          meta(t("触发条件", "Schedule"), s.timing(j))
          meta(
            t("文件创建时间", "File created"),
            j.created.map {
              Date(timeIntervalSince1970: Double($0)).formatted(
                .dateTime.year().month().day().hour().minute().locale(
                  Locale(identifier: s.english ? "en_US" : "zh_CN")))
            } ?? "—"
          )
          .help(
            t(
              "启动配置文件的创建时间；复制或更新会改变它。",
              "Configuration file birth date; copying or updating may change it."))
          if let p = j.pid { meta("PID", String(p)) }
          if let cpu = j.cpu, let ram = j.memory {
            meta(
              t("CPU / 内存", "CPU / memory"),
              String(format: "%.1f%%  /  %.1f MB", cpu, Double(ram) / 1024))
          }
          if let runs = j.runs { meta(t("本轮启动次数", "Launches"), String(runs)) }
          if let exit = j.last {
            meta(t("上次退出码", "Last exit"), exit == 0 ? t("0 · 正常", "0 · OK") : String(exit))
          }
        }
        actions
        Button {
          s.sheet = Selection(job: j, op: "codex")
        } label: {
          Label(t("请 Codex 排查", "Ask Codex"), systemImage: "sparkles").frame(maxWidth: .infinity)
        }.buttonStyle(.borderedProminent).controlSize(.large).disabled(s.busy)
        Divider()
        Text(t("任务标识", "Service ID")).font(.caption).foregroundStyle(.secondary)
        Text(j.label).font(.system(size: 12, design: .monospaced)).textSelection(.enabled)
        if !j.path.isEmpty {
          Text((j.path as NSString).abbreviatingWithTildeInPath).font(.caption).foregroundStyle(
            .secondary
          ).textSelection(.enabled)
        }
        HStack {
          if FileManager.default.fileExists(atPath: j.path) {
            Button(t("在访达显示", "Reveal file")) {
              NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: j.path)])
            }
          }
          if let log = j.log {
            Button(t("定位日志", "Reveal log")) {
              NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: log)])
            }
          }
        }
      }.padding(20).frame(maxWidth: .infinity, alignment: .leading)
    }
  }
  func action(_ key: String, _ label: String) -> some View {
    Button(label) { s.sheet = Selection(job: j, op: key) }.disabled(s.busy)
  }
  @ViewBuilder var actions: some View {
    Divider()
    if !j.manageable {
      Label(
        t(
          "仅查看 · 由系统或其他应用管理，或配置未通过检查。", "View only · Managed externally or ownership checks failed."
        ), systemImage: "lock"
      ).font(.callout).foregroundStyle(.secondary)
      Button(t("打开系统设置", "Open System Settings")) { settings() }
    } else if j.scope == "archive" {
      action("restore", t("恢复配置", "Restore file"))
    } else {
      HStack {
        if j.loaded {
          if j.pid == nil || j.disabled {
            action("start", j.disabled ? t("启用", "Enable") : t("立即运行", "Run now")).disabled(
              !j.missing.isEmpty)
          } else {
            action("restart", t("重启", "Restart")).disabled(!j.missing.isEmpty)
          }
          action("pause", t("暂停", "Pause"))
        } else {
          action("start", t("启用并加载", "Enable & load")).disabled(!j.missing.isEmpty)
        }
        if !j.disabled { action("disable", t("停用", "Disable")) }
        if !j.loaded { action("archive", t("归档清理", "Archive")) }
      }.controlSize(.regular)
      Text(
        j.loaded
          ? t("暂停到下次登录。要移除配置，请先暂停或停用。", "Pause for this login. Pause or disable before archiving.")
          : t("归档只移走启动配置，可恢复。", "Archiving moves only the configuration and can be undone.")
      ).font(.caption).foregroundStyle(.secondary)
    }
  }
}
