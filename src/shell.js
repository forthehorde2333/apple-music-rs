(function () {
  var ICONS = {
    min: '<svg viewBox="0 0 10 10"><path d="M0 5 H10"/></svg>',
    max: '<svg viewBox="0 0 10 10"><path d="M0.5 0.5 H9.5 V9.5 H0.5 Z"/></svg>',
    restore: '<svg viewBox="0 0 10 10"><path d="M2.5 2.5 H9.5 V9.5 H2.5 Z"/><path d="M0.5 0.5 H7.5"/><path d="M0.5 0.5 V7.5"/></svg>',
    close: '<svg viewBox="0 0 10 10"><path d="M0 0 L10 10 M10 0 L0 10"/></svg>'
  };

  function mount() {
    // wry 在 Windows 上把脚本注入所有 frame。iframe 内不能画标题栏，
    // 否则登录/授权弹窗里会出现重复的三个按钮。
    if (window.top !== window.self) return;
    if (document.getElementById('__shell_titlebar')) return;
    var root = document.documentElement;
    if (!root) return;

    // 压扁规则只作用主站：登录页（idmsa/appleid/account）是传统滚动页，
    // 全局 overflow:hidden 会让登录表单在最小窗口下无法滚动。
    if (location.host === 'music.apple.com') {
      root.classList.add('shell-squash');
    }

    var style = document.createElement('style');
    style.id = '__shell_style';
    style.textContent = `__CSS__`;
    root.appendChild(style);

    var bar = document.createElement('div');
    bar.id = '__shell_titlebar';

    var box = document.createElement('div');
    box.id = '__shell_controls';

    [ ['min', '最小化', ICONS.min],
      ['max', '最大化', ICONS.max],
      ['close', '关闭', ICONS.close]
    ].forEach(function (spec) {
      var b = document.createElement('button');
      b.className = '__shell-' + spec[0];
      b.setAttribute('aria-label', spec[1]);
      b.innerHTML = spec[2];
      b.addEventListener('click', function () {
        window.ipc.postMessage(JSON.stringify({ cmd: spec[0] }));
      });
      box.appendChild(b);
    });

    bar.appendChild(box);
    root.appendChild(bar);

    var toast = document.createElement('div');
    toast.id = '__shell_toast';
    root.appendChild(toast);

    // Rust 侧在最大化状态变化时调用，切换 □ / ❐
    window.__shell_set_maximized = function (isMax) {
      var btn = document.querySelector('.__shell-max');
      if (!btn) return;
      var want = isMax ? '还原' : '最大化';
      if (btn.getAttribute('aria-label') === want) return;
      btn.setAttribute('aria-label', want);
      btn.innerHTML = isMax ? ICONS.restore : ICONS.max;
    };

    window.__shell_toast = function (msg) {
      toast.textContent = msg;
      toast.style.display = 'block';
      setTimeout(function () { toast.style.display = 'none'; }, 6000);
    };
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', mount);
  } else {
    mount();
  }
})();