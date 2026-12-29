use crate::inspect::Service;
/// Suggestions only. No service's privileges depend on a description or publisher name.
pub fn explain(s: &Service) -> (String, String) {
    let id = s.label.to_ascii_lowercase();
    let facts = [
        (
            "com.docker.vmnetd",
            "Docker 的网络助手，为容器提供网络支持。",
            "Helps Docker containers use networking.",
        ),
        (
            "com.docker.socket",
            "让本机工具通过套接字连接 Docker。",
            "Helps local tools connect to Docker through its socket.",
        ),
        (
            "cloudflared",
            "保持 Cloudflare 隧道连接，关闭可能影响访问。",
            "Keeps a Cloudflare tunnel connected.",
        ),
        (
            "chromoting",
            "Chrome 远程桌面的连接组件。",
            "Helps Chrome Remote Desktop handle connections.",
        ),
        (
            "com.google.keystone",
            "Google 旧更新组件的登记，可能只是占位。",
            "A legacy Google software update registration; may be a placeholder.",
        ),
        (
            "com.google.googleupdater",
            "为 Google 软件检查更新。",
            "Checks for updates to Google software.",
        ),
        (
            "orbstack",
            "为 OrbStack 提供容器与虚拟机辅助功能。",
            "Supports OrbStack containers and virtual machines.",
        ),
        (
            "tailscale",
            "帮助 Tailscale 在登录后连接设备。",
            "Helps Tailscale connect devices after login.",
        ),
        (
            "com.logi.cp-dev-mgr",
            "管理罗技设备的自定义按键和手势。",
            "Manages custom buttons and gestures on Logitech devices.",
        ),
        (
            "com.logi.optionsplus",
            "维护罗技 Options+ 组件。",
            "Maintains Logitech Options+ components.",
        ),
        (
            "logirightsight",
            "为罗技摄像头提供智能取景。",
            "Supports camera framing on Logitech webcams.",
        ),
        (
            "com.apple.stocks",
            "在后台更新股市数据。",
            "Refreshes Apple Stocks data in the background.",
        ),
        (
            "actions.runner.",
            "接收并运行分配给本机的 GitHub Actions 工作。",
            "Runs GitHub Actions jobs assigned to this computer.",
        ),
        (
            "steamclean",
            "为 Steam 执行清理任务。",
            "Performs housekeeping for Steam.",
        ),
        (
            "com.tencent.wework",
            "帮助企业微信的不同组件互相通信。",
            "Helps WeCom components communicate.",
        ),
        (
            "com.openai.sky.dive",
            "OpenAI 应用使用的本机辅助组件。",
            "A local helper used by an OpenAI app.",
        ),
        (
            "uuremote",
            "帮助 UU 远程处理远程连接。",
            "Helps UU Remote handle remote connections.",
        ),
        (
            "clash",
            "帮助代理应用管理网络设置。",
            "Helps a proxy app manage network settings.",
        ),
        (
            "backup",
            "名称表明这可能是备份任务，请先确认备份是否可用。",
            "Looks like a backup task. Check your backups before stopping it.",
        ),
        (
            "updater",
            "名称表明它可能负责检查软件更新。",
            "Likely checks for software updates, based on its name.",
        ),
        (
            "watchdog",
            "可能会检查另一个服务，并在它停止时恢复它。",
            "Likely checks another service and tries to keep it running.",
        ),
    ];
    for (key, zh, en) in facts {
        if id.contains(key) {
            return (zh.into(), en.into());
        }
    }
    if s.executable == "caffeinate" {
        return (
            "请求 Mac 保持唤醒，避免长任务因休眠中断。".into(),
            "Asks your Mac to stay awake during long-running work.".into(),
        );
    }
    if !s.script.is_empty() {
        return (
            format!("用 {} 运行 {}。具体用途待确认。", s.executable, s.script),
            format!(
                "Runs {} with {}. Purpose not yet verified.",
                s.script, s.executable
            ),
        );
    }
    let owner = s.label.split('.').nth(1).unwrap_or(&s.label);
    (
        format!("由 {} 登记的后台任务，用途待确认。", owner),
        format!("Background task labeled {owner}. Purpose not yet verified."),
    )
}
