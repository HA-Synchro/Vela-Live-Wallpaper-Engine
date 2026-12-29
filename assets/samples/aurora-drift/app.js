(function () {
  'use strict';
  var canvas = document.getElementById('scene');
  var ctx = canvas.getContext('2d');
  var props = { speed: 1, accent: '#7C6CFF', bloom: true };
  var colors = ['#7C6CFF', '#55D6C2', '#4D8DFF', '#C77DFF', '#3EE0C8'];
  var phase = 0;

  function resize() {
    var dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.max(1, Math.floor(window.innerWidth * dpr));
    canvas.height = Math.max(1, Math.floor(window.innerHeight * dpr));
    canvas.style.width = window.innerWidth + 'px';
    canvas.style.height = window.innerHeight + 'px';
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    draw(0);
  }

  function hexToRgb(hex) {
    var value = parseInt((hex || '#7C6CFF').slice(1), 16);
    return [(value >> 16) & 255, (value >> 8) & 255, value & 255];
  }

  function draw(dt) {
    var w = window.innerWidth;
    var h = window.innerHeight;
    phase += dt * 0.00018 * props.speed;

    var sky = ctx.createLinearGradient(0, 0, 0, h);
    sky.addColorStop(0, '#05070d');
    sky.addColorStop(0.55, '#0B1226');
    sky.addColorStop(1, '#0B0D12');
    ctx.fillStyle = sky;
    ctx.fillRect(0, 0, w, h);

    // distant stars
    ctx.fillStyle = 'rgba(246,242,234,0.55)';
    for (var i = 0; i < 70; i += 1) {
      var sx = ((i * 7919) % 1000) / 1000 * w;
      var sy = ((i * 104729) % 1000) / 1000 * h * 0.55;
      var tw = 0.4 + 0.6 * Math.abs(Math.sin(phase * 2 + i));
      ctx.globalAlpha = 0.35 * tw;
      ctx.fillRect(sx, sy, 1.4, 1.4);
    }
    ctx.globalAlpha = 1;

    var base = hexToRgb(props.accent);
    ctx.globalCompositeOperation = 'lighter';
    var ribbons = 5;
    for (var r = 0; r < ribbons; r += 1) {
      var rgb = colors[r % colors.length];
      var mix = r === 0 || r === 3 ? base : hexToRgb(rgb);
      var offset = r * 0.9;
      var ribbonHeight = h * (0.16 + 0.05 * Math.sin(phase * 3 + r));
      var top = h * 0.16 + r * h * 0.055;
      var g = ctx.createLinearGradient(0, top, 0, top + ribbonHeight * 2.4);
      g.addColorStop(0, 'rgba(' + mix[0] + ',' + mix[1] + ',' + mix[2] + ',' + (props.bloom ? 0.30 : 0.18) + ')');
      g.addColorStop(1, 'rgba(' + mix[0] + ',' + mix[1] + ',' + mix[2] + ',0)');
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.moveTo(0, top);
      for (var x = 0; x <= w; x += 16) {
        var t = x / Math.max(1, w);
        var wave = Math.sin(t * 6.2 + phase * 2.4 + offset) * h * 0.055 + Math.sin(t * 2.1 - phase * 1.3 + offset * 1.7) * h * 0.035;
        ctx.lineTo(x, top + wave);
      }
      for (var x2 = w; x2 >= 0; x2 -= 16) {
        var t2 = x2 / Math.max(1, w);
        var wave2 = Math.sin(t2 * 6.2 + phase * 2.4 + offset + 0.8) * h * 0.055 + Math.sin(t2 * 2.1 - phase * 1.3 + offset * 1.7) * h * 0.035;
        ctx.lineTo(x2, top + wave2 + ribbonHeight * 2.4);
      }
      ctx.closePath();
      ctx.fill();
    }
    ctx.globalCompositeOperation = 'source-over';

    // dark earth silhouette
    var earth = ctx.createLinearGradient(0, h * 0.82, 0, h);
    earth.addColorStop(0, 'rgba(5,7,13,0)');
    earth.addColorStop(1, 'rgba(5,7,13,0.95)');
    ctx.fillStyle = earth;
    ctx.fillRect(0, h * 0.8, w, h * 0.2);
  }

  var last = 0;
  var running = true;
  function frame(ts) {
    if (!running) return;
    var dt = last ? Math.min(50, ts - last) : 16;
    last = ts;
    draw(dt);
    window.requestAnimationFrame(frame);
  }

  Vela.on('properties', function (values) {
    props = { speed: values.speed, accent: values.accent, bloom: values.bloom };
    draw(0);
  });
  Vela.on('state', function (state) {
    if (state === 'paused') {
      running = false;
    } else if (!running) {
      running = true;
      last = 0;
      window.requestAnimationFrame(frame);
    }
  });

  window.addEventListener('resize', resize);
  resize();
  if (!Vela.env.reducedMotion) window.requestAnimationFrame(frame);
  Vela.ready();
})();
