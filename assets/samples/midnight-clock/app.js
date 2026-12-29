(function () {
  'use strict';
  var canvas = document.getElementById('scene');
  var ctx = canvas.getContext('2d');
  var props = { seconds: true, accent: '#F6F2EA', format: '24' };
  var raf = null;

  function resize() {
    var dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.max(1, Math.floor(window.innerWidth * dpr));
    canvas.height = Math.max(1, Math.floor(window.innerHeight * dpr));
    canvas.style.width = window.innerWidth + 'px';
    canvas.style.height = window.innerHeight + 'px';
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    draw();
  }

  function pad(n) {
    return (n < 10 ? '0' : '') + n;
  }

  function draw() {
    var w = window.innerWidth;
    var h = window.innerHeight;
    var now = new Date();

    var bg = ctx.createRadialGradient(w / 2, h * 0.46, 0, w / 2, h * 0.46, Math.max(w, h) * 0.7);
    bg.addColorStop(0, '#141a2b');
    bg.addColorStop(0.55, '#0b0e18');
    bg.addColorStop(1, '#05070c');
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, w, h);

    // stars
    ctx.fillStyle = 'rgba(246,242,234,0.4)';
    for (var s = 0; s < 80; s += 1) {
      var sx = ((s * 7919) % 1000) / 1000 * w;
      var sy = ((s * 104729) % 1000) / 1000 * h;
      ctx.fillRect(sx, sy, 1.2, 1.2);
    }

    var hours24 = now.getHours();
    var hours = hours24;
    var suffix = '';
    if (props.format === '12') {
      suffix = hours24 >= 12 ? ' PM' : ' AM';
      hours = hours24 % 12;
      if (hours === 0) hours = 12;
    }
    var time = pad(hours) + ':' + pad(now.getMinutes()) + (props.seconds ? ':' + pad(now.getSeconds()) : '');
    var dateText = now.toLocaleDateString('en-US', { weekday: 'long', month: 'long', day: 'numeric' }).toUpperCase();

    var unit = Math.min(w, h);
    var timeSize = unit * (props.seconds ? 0.19 : 0.21);
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';

    // accent underline
    ctx.fillStyle = props.accent;
    ctx.globalAlpha = 0.9;
    ctx.fillRect(w / 2 - unit * 0.035, h * 0.5 + timeSize * 0.5 + unit * 0.02, unit * 0.07, 2);
    ctx.globalAlpha = 1;

    ctx.font = '600 ' + timeSize + 'px "Segoe UI Variable Display", "Segoe UI", Arial, sans-serif';
    ctx.fillStyle = props.accent;
    ctx.shadowColor = props.accent;
    ctx.shadowBlur = unit * 0.02;
    ctx.fillText(time + suffix, w / 2, h * 0.47);
    ctx.shadowBlur = 0;

    ctx.font = '600 ' + Math.round(unit * 0.032) + 'px "Segoe UI Variable Text", "Segoe UI", Arial, sans-serif';
    ctx.fillStyle = 'rgba(246, 242, 234, 0.62)';
    ctx.fillText(dateText.split('').join(String.fromCharCode(8202)), w / 2, h * 0.47 + timeSize * 0.62);
  }

  function loop() {
    raf = null;
    draw();
    if (running) raf = window.requestAnimationFrame(loop);
  }

  var running = true;
  Vela.on('properties', function (values) {
    props = { seconds: values.seconds, accent: values.accent, format: values.format };
    draw();
  });
  Vela.on('state', function (state) {
    if (state === 'paused') {
      running = false;
      if (raf !== null) window.cancelAnimationFrame(raf);
      raf = null;
    } else if (!running) {
      running = true;
      loop();
    }
  });
  window.addEventListener('resize', resize);
  resize();
  if (!Vela.env.reducedMotion) loop();
  window.setInterval(draw, 1000);
  Vela.ready();
})();
