(function () {
  'use strict';
  var canvas = document.getElementById('scene');
  var ctx = canvas.getContext('2d');
  var props = { intensity: 1, tint: '#9DB8E8', streaks: true };
  var drops = [];
  var streaks = [];

  function hexToRgb(hex) {
    var value = parseInt((hex || '#9DB8E8').slice(1), 16);
    return [(value >> 16) & 255, (value >> 8) & 255, value & 255];
  }

  function makeDrops() {
    drops = [];
    var w = window.innerWidth;
    var h = window.innerHeight;
    var count = Math.round(46 * props.intensity);
    for (var i = 0; i < count; i += 1) {
      drops.push({
        x: Math.random() * w,
        y: Math.random() * h,
        r: 1.5 + Math.random() * 4.5,
        vy: 20 + Math.random() * 130 * props.intensity,
        wobble: Math.random() * Math.PI * 2,
        trail: 6 + Math.random() * 26
      });
    }
    streaks = [];
    var streakCount = Math.round(60 * props.intensity);
    for (var s = 0; s < streakCount; s += 1) {
      streaks.push({
        x: Math.random() * w,
        y: Math.random() * h,
        len: 16 + Math.random() * 50,
        vy: 500 + Math.random() * 600,
        alpha: 0.04 + Math.random() * 0.1
      });
    }
  }

  function resize() {
    var dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.max(1, Math.floor(window.innerWidth * dpr));
    canvas.height = Math.max(1, Math.floor(window.innerHeight * dpr));
    canvas.style.width = window.innerWidth + 'px';
    canvas.style.height = window.innerHeight + 'px';
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    makeDrops();
    draw(0);
  }

  function draw(dt) {
    var w = window.innerWidth;
    var h = window.innerHeight;
    var tint = hexToRgb(props.tint);
    var seconds = dt / 1000;

    var bg = ctx.createLinearGradient(0, 0, 0, h);
    bg.addColorStop(0, '#0a1020');
    bg.addColorStop(0.55, '#101a30');
    bg.addColorStop(1, '#070b16');
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, w, h);

    // blurred city lights behind the glass
    for (var l = 0; l < 7; l += 1) {
      var lx = ((l * 331) % 1000) / 1000 * w;
      var ly = h * (0.35 + (((l * 733) % 100) / 100) * 0.45);
      var light = ctx.createRadialGradient(lx, ly, 0, lx, ly, h * 0.22);
      var warm = l % 2 === 0 ? '255, 190, 120' : '120, 170, 255';
      light.addColorStop(0, 'rgba(' + warm + ',0.12)');
      light.addColorStop(1, 'rgba(' + warm + ',0)');
      ctx.fillStyle = light;
      ctx.fillRect(lx - h * 0.25, ly - h * 0.25, h * 0.5, h * 0.5);
    }

    if (props.streaks) {
      ctx.strokeStyle = 'rgba(' + tint[0] + ',' + tint[1] + ',' + tint[2] + ',1)';
      ctx.lineWidth = 1;
      for (var i = 0; i < streaks.length; i += 1) {
        var st = streaks[i];
        st.y += st.vy * seconds;
        if (st.y > h + st.len) {
          st.y = -st.len;
          st.x = Math.random() * w;
        }
        ctx.globalAlpha = st.alpha;
        ctx.beginPath();
        ctx.moveTo(st.x, st.y);
        ctx.lineTo(st.x - 3, st.y + st.len);
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
    }

    for (var d = 0; d < drops.length; d += 1) {
      var drop = drops[d];
      drop.wobble += seconds * 2;
      drop.y += drop.vy * seconds * (0.55 + 0.45 * Math.abs(Math.sin(drop.wobble)));
      drop.x += Math.sin(drop.wobble * 1.7) * 6 * seconds;
      if (drop.y > h + 20) {
        drop.y = -20;
        drop.x = Math.random() * w;
      }
      // trail
      var trail = ctx.createLinearGradient(drop.x, drop.y - drop.trail, drop.x, drop.y);
      trail.addColorStop(0, 'rgba(' + tint[0] + ',' + tint[1] + ',' + tint[2] + ',0)');
      trail.addColorStop(1, 'rgba(' + tint[0] + ',' + tint[1] + ',' + tint[2] + ',0.20)');
      ctx.fillStyle = trail;
      ctx.fillRect(drop.x - drop.r * 0.45, drop.y - drop.trail, drop.r * 0.9, drop.trail);
      // bead
      var bead = ctx.createRadialGradient(drop.x - drop.r * 0.3, drop.y - drop.r * 0.3, 0, drop.x, drop.y, drop.r);
      bead.addColorStop(0, 'rgba(255,255,255,0.55)');
      bead.addColorStop(0.4, 'rgba(' + tint[0] + ',' + tint[1] + ',' + tint[2] + ',0.55)');
      bead.addColorStop(1, 'rgba(' + tint[0] + ',' + tint[1] + ',' + tint[2] + ',0.08)');
      ctx.fillStyle = bead;
      ctx.beginPath();
      ctx.arc(drop.x, drop.y, drop.r, 0, Math.PI * 2);
      ctx.fill();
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
    var previousIntensity = props.intensity;
    props = { intensity: values.intensity, tint: values.tint, streaks: values.streaks };
    if (previousIntensity !== props.intensity) makeDrops();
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
