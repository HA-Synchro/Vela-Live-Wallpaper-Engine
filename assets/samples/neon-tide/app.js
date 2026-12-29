(function () {
  'use strict';
  var canvas = document.getElementById('scene');
  var ctx = canvas.getContext('2d');
  var props = { speed: 0.8, palette: 'violet-cyan', foam: true };
  var palettes = {
    'violet-cyan': { bg: ['#05070f', '#0b1230', '#0a2a3a'], wave: ['#7C6CFF', '#55D6C2', '#3E8BFF'], foam: '#B8FFF2' },
    sunset: { bg: ['#12060f', '#2a0f1f', '#3a1a12'], wave: ['#FF7A88', '#FFB35C', '#C77DFF'], foam: '#FFE2B8' },
    emerald: { bg: ['#03110d', '#062a20', '#0a3a2a'], wave: ['#55D6C2', '#3EE0A0', '#2E9BFF'], foam: '#C8FFE4' }
  };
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

  function draw(dt) {
    var w = window.innerWidth;
    var h = window.innerHeight;
    var pal = palettes[props.palette] || palettes['violet-cyan'];
    phase += dt * 0.0006 * props.speed;

    var sky = ctx.createLinearGradient(0, 0, 0, h);
    sky.addColorStop(0, pal.bg[0]);
    sky.addColorStop(0.6, pal.bg[1]);
    sky.addColorStop(1, pal.bg[2]);
    ctx.fillStyle = sky;
    ctx.fillRect(0, 0, w, h);

    var horizon = h * 0.52;
    // moon glow
    var moon = ctx.createRadialGradient(w * 0.72, horizon * 0.42, 0, w * 0.72, horizon * 0.42, h * 0.32);
    moon.addColorStop(0, 'rgba(246,242,234,0.85)');
    moon.addColorStop(0.06, 'rgba(246,242,234,0.35)');
    moon.addColorStop(1, 'rgba(246,242,234,0)');
    ctx.fillStyle = moon;
    ctx.fillRect(0, 0, w, horizon + 10);

    var lines = 11;
    for (var i = 0; i < lines; i += 1) {
      var t = i / (lines - 1);
      var y0 = horizon + t * t * (h - horizon) * 0.96;
      var amp = h * 0.028 * (0.4 + t);
      var colorIndex = i % pal.wave.length;
      ctx.beginPath();
      for (var x = 0; x <= w; x += 12) {
        var nx = x / Math.max(1, w);
        var y = y0 + Math.sin(nx * 5.5 + phase * (1.2 + t) + i * 0.9) * amp + Math.sin(nx * 11 - phase * 0.7 + i) * amp * 0.35;
        if (x === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.strokeStyle = pal.wave[colorIndex];
      ctx.globalAlpha = 0.25 + 0.65 * t;
      ctx.lineWidth = 1.2 + t * 1.8;
      ctx.shadowColor = pal.wave[colorIndex];
      ctx.shadowBlur = 14;
      ctx.stroke();
    }
    ctx.shadowBlur = 0;
    ctx.globalAlpha = 1;

    if (props.foam) {
      var yf = horizon + 4;
      ctx.beginPath();
      for (var fx = 0; fx <= w; fx += 10) {
        var nfx = fx / Math.max(1, w);
        var fy = yf + Math.sin(nfx * 14 + phase * 2.2) * 3 + Math.sin(nfx * 31 - phase) * 1.5;
        if (fx === 0) ctx.moveTo(fx, fy);
        else ctx.lineTo(fx, fy);
      }
      ctx.strokeStyle = pal.foam;
      ctx.globalAlpha = 0.7;
      ctx.lineWidth = 1.6;
      ctx.shadowColor = pal.foam;
      ctx.shadowBlur = 10;
      ctx.stroke();
      ctx.shadowBlur = 0;
      ctx.globalAlpha = 1;
    }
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
    props = { speed: values.speed, palette: values.palette, foam: values.foam };
    draw(0);
  });
  Vela.on('state', function (state) {
    if (state === 'paused') running = false;
    else if (!running) {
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
