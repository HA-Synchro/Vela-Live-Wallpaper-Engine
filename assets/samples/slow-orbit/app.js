(function () {
  'use strict';
  var canvas = document.getElementById('scene');
  var ctx = canvas.getContext('2d');
  var props = { speed: 0.5, glow: '#7C6CFF', trails: true };
  var time = 0;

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
    time += dt * 0.001 * (0.4 + props.speed);
    var cx = w / 2;
    var cy = h / 2;
    var unit = Math.min(w, h);
    var glow = hexToRgb(props.glow);

    var bg = ctx.createRadialGradient(cx, cy, 0, cx, cy, unit * 0.85);
    bg.addColorStop(0, '#111726');
    bg.addColorStop(0.5, '#0A0D16');
    bg.addColorStop(1, '#05070c');
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, w, h);

    // stars
    ctx.fillStyle = 'rgba(246,242,234,0.5)';
    for (var s = 0; s < 90; s += 1) {
      var sx = ((s * 7919) % 1000) / 1000 * w;
      var sy = ((s * 104729) % 1000) / 1000 * h;
      ctx.globalAlpha = 0.2 + 0.4 * Math.abs(Math.sin(time + s));
      ctx.fillRect(sx, sy, 1.3, 1.3);
    }
    ctx.globalAlpha = 1;

    // central star
    var star = ctx.createRadialGradient(cx, cy, 0, cx, cy, unit * 0.16);
    star.addColorStop(0, 'rgba(255,255,255,0.98)');
    star.addColorStop(0.18, 'rgba(' + glow[0] + ',' + glow[1] + ',' + glow[2] + ',0.85)');
    star.addColorStop(1, 'rgba(' + glow[0] + ',' + glow[1] + ',' + glow[2] + ',0)');
    ctx.fillStyle = star;
    ctx.beginPath();
    ctx.arc(cx, cy, unit * 0.16, 0, Math.PI * 2);
    ctx.fill();

    var rings = 5;
    for (var r = 0; r < rings; r += 1) {
      var radius = unit * (0.13 + r * 0.075);
      var tilt = 0.32 + r * 0.03;
      var direction = r % 2 === 0 ? 1 : -1;
      var angle = time * (0.55 + r * 0.16) * direction + r * 1.7;

      ctx.save();
      ctx.translate(cx, cy);
      ctx.scale(1, 1 - tilt);

      ctx.strokeStyle = 'rgba(' + glow[0] + ',' + glow[1] + ',' + glow[2] + ',0.22)';
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      ctx.arc(0, 0, radius, 0, Math.PI * 2);
      ctx.stroke();

      if (props.trails) {
        ctx.strokeStyle = 'rgba(' + glow[0] + ',' + glow[1] + ',' + glow[2] + ',0.75)';
        ctx.lineWidth = 2;
        ctx.shadowColor = props.glow;
        ctx.shadowBlur = 16;
        ctx.beginPath();
        ctx.arc(0, 0, radius, angle, angle + 1.3, false);
        ctx.stroke();
        ctx.shadowBlur = 0;
      }

      var px = Math.cos(angle) * radius;
      var py = Math.sin(angle) * radius;
      var planet = ctx.createRadialGradient(px, py, 0, px, py, unit * 0.022);
      planet.addColorStop(0, 'rgba(255,255,255,1)');
      planet.addColorStop(0.5, 'rgba(' + glow[0] + ',' + glow[1] + ',' + glow[2] + ',0.9)');
      planet.addColorStop(1, 'rgba(' + glow[0] + ',' + glow[1] + ',' + glow[2] + ',0)');
      ctx.fillStyle = planet;
      ctx.beginPath();
      ctx.arc(px, py, unit * 0.022, 0, Math.PI * 2);
      ctx.fill();
      ctx.restore();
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
    props = { speed: values.speed, glow: values.glow, trails: values.trails };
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
