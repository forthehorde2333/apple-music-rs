(function () {
  function mount() {
    if (document.getElementById('__shell_controls')) return;
    var root = document.documentElement;
    if (!root) return;

    var style = document.createElement('style');
    style.id = '__shell_style';
    style.textContent = `__CSS__`;
    root.appendChild(style);

    var drag = document.createElement('div');
    drag.id = '__shell_drag_region';
    root.appendChild(drag);

    var box = document.createElement('div');
    box.id = '__shell_controls';
    [['close', '关闭'], ['min', '最小化'], ['max', '最大化']].forEach(function (pair) {
      var b = document.createElement('button');
      b.className = '__shell-' + pair[0];
      b.setAttribute('aria-label', pair[1]);
      b.addEventListener('click', function () {
        window.ipc.postMessage(JSON.stringify({ cmd: pair[0] }));
      });
      box.appendChild(b);
    });
    root.appendChild(box);

    var toast = document.createElement('div');
    toast.id = '__shell_toast';
    root.appendChild(toast);

    var hotW = __HOTW__, hotH = __H__;
    function update(e) {
      var on = e.clientX >= 0 && e.clientX < hotW && e.clientY >= 0 && e.clientY < hotH;
      box.classList.toggle('visible', on);
    }
    document.addEventListener('mousemove', update);
    document.addEventListener('mouseleave', function () { box.classList.remove('visible'); });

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