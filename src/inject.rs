pub const DRAG_REGION_HEIGHT: u32 = 40;

pub fn initialization_script() -> String {
    format!(
        r#"
(function () {{
  if (document.getElementById('__shell_controls')) return;

  var style = document.createElement('style');
  style.id = '__shell_style';
  style.textContent = `
    html {{ padding-top: {h}px !important; box-sizing: border-box; }}
    #__shell_drag_region {{
      position: fixed; top: 0; left: 0; right: 0; height: {h}px;
      app-region: drag; -webkit-app-region: drag;
      z-index: 2147483646; background: transparent;
      pointer-events: none;
    }}
    #__shell_controls {{
      position: fixed; top: 14px; left: 16px;
      display: flex; gap: 8px;
      app-region: no-drag; -webkit-app-region: no-drag;
      z-index: 2147483647;
      opacity: 0; transition: opacity 160ms ease;
    }}
    #__shell_controls.visible {{ opacity: 1; }}
    #__shell_controls button {{
      width: 12px; height: 12px; border-radius: 50%;
      border: none; padding: 0; cursor: pointer;
    }}
    .__shell-close {{ background: #ff5f57; }}
    .__shell-min   {{ background: #febc2e; }}
    .__shell-max   {{ background: #28c840; }}
    #__shell_toast {{
      position: fixed; bottom: 24px; left: 50%; transform: translateX(-50%);
      background: rgba(30,30,30,.95); color: #fff; padding: 10px 16px;
      border-radius: 8px; font: 13px system-ui; display: none;
      z-index: 2147483647; max-width: 80vw;
    }}
  `;
  document.documentElement.appendChild(style);

  var drag = document.createElement('div');
  drag.id = '__shell_drag_region';
  document.documentElement.appendChild(drag);

  var box = document.createElement('div');
  box.id = '__shell_controls';
  ['close', 'min', 'max'].forEach(function (k) {{
    var b = document.createElement('button');
    b.className = '__shell-' + k;
    b.setAttribute('aria-label', k);
    b.addEventListener('click', function () {{
      window.ipc.postMessage(JSON.stringify({{ cmd: k }}));
    }});
    box.appendChild(b);
  }});
  document.documentElement.appendChild(box);

  var toast = document.createElement('div');
  toast.id = '__shell_toast';
  document.documentElement.appendChild(toast);

  // 用 mousemove 在 document 上监听（拖动区 pointer-events:none 后能收到）
  document.addEventListener('mousemove', function (e) {{
    box.classList.toggle('visible', e.clientX < 160 && e.clientY < 60);
  }});
  // 兜底：鼠标进入窗口顶部时也显示
  document.addEventListener('mouseover', function (e) {{
    if (e.clientY < 60 && e.clientX < 160) box.classList.add('visible');
  }});

  window.__shell_toast = function (msg) {{
    toast.textContent = msg;
    toast.style.display = 'block';
    setTimeout(function () {{ toast.style.display = 'none'; }}, 6000);
  }};
}})();
"#,
        h = DRAG_REGION_HEIGHT
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_is_idempotent() {
        let s = initialization_script();
        assert!(
            s.contains("getElementById('__shell_controls')"),
            "必须用 getElementById 检查是否已注入"
        );
    }

    #[test]
    fn script_contains_all_three_buttons() {
        let s = initialization_script();
        for cls in ["__shell-close", "__shell-min", "__shell-max"] {
            assert!(s.contains(cls), "缺少按钮 {cls}");
        }
    }

    #[test]
    fn script_sets_padding_top() {
        let s = initialization_script();
        assert!(s.contains("padding-top"), "必须把内容下移");
        assert!(s.contains("40"), "padding 值必须是 40px");
    }

    #[test]
    fn drag_region_uses_app_region() {
        let s = initialization_script();
        assert!(s.contains("app-region: drag"), "拖动区必须用 app-region");
        assert!(s.contains("app-region: no-drag"), "按钮必须 no-drag");
    }
}