(function () {
  'use strict';
  var canvas = document.getElementById('scene');
  var ctx = canvas.getContext('2d');
  var props = { mist: 0.7, depth: 'mid', fireflies: true };
  var phase = 0;

  function seeded(n) {
    var x = Math.sin(n * 127.1 + 311.7) * 43758.5453;
    return x - Math.floor(x);
  }

  function resize() {
    var dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.max(1, Math.floor(window.innerWidth * dpr));
    canvas.height = Math.max(1, Math.floor(window.innerHeight * dpr));
    canvas.style.width = window.innerWidth + 'px';
    canvas.style.height = window.innerHeight + 'px';
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    draw(0);
  }

  function drawTree(x, baseY, height, color, seed) {
    var width = height * 0.34;
    ctx.fillStyle = color;
    for (var tier = 0; tier < 4; tier += 1) {
      var t = tier / 4;
      var top = baseY - height + t * height * 0.72;
      var spread = width * (0.35 + t * 0.75);
      ctx.beginPath();
      ctx.moveTo(x + (seeded(seed + tier) - 0.5) * 4, top);
      ctx.lineTo(x + spread, top + height * 0.34);
      ctx.lineTo(x - spread, top + height * 0.34);
      ctx.closePath();
      ctx.fill();
    }
    ctx.fillRect(x - height * 0.025, baseY - height * 0.12, height * 0.05, height * 0.14);
  }

  function draw(dt) {
    var w = window.innerWidth;
    var h = window.innerHeight;
    phase += dt * 0.0004 * props.mist;
    var layers = props.depth === 'far' ? 2 : props.depth === 'near' ? 4 : 3;

    var sky = ctx.createLinearGradient(0, 0, 0, h);
    sky.addColorStop(0, '#0c1a1c');
    sky.addColorStop(0.45, '#16332e');
    sky.addColorStop(1, '#08120f');
    ctx.fillStyle = sky;
    ctx.fillRect(0, 0, w, h);

    // moon haze
    var haze = ctx.createRadialGradient(w * 0.28, h * 0.22, 0, w * 0.28, h * 0.22, h * 0.5);
    haze.addColorStop(0, 'rgba(180, 230, 210, 0.28)');
    haze.addColorStop(1, 'rgba(180, 230, 210, 0)');
    ctx.fillStyle = haze;
    ctx.fillRect(0, 0, w, h);

    var layerColors = ['rgba(22, 48, 42, 0.75)', 'rgba(14, 34, 30, 0.9)', 'rgba(8, 22, 19, 0.96)', 'rgba(4, 12, 10, 1)'];
    for (var layer = 0; layer < layers; layer += 1) {
      var baseY = h * (0.66 + layer * 0.095);
      var treeHeight = h * (0.26 + layer * 0.09);
      var spacing = w / (9 + layer * 3);
      var drift = (phase * (0.3 + layer * 0.25)) % spacing;
      ctx.fillStyle = layerColors[Math.min(layer, layerColors.length - 1)];
      for (var i = -1; i < 12 + layer * 3; i += 1) {
        var x = i * spacing + seeded(i + layer * 31) * spacing * 0.7 - drift;
        var scale = 0.72 + seeded(i * 3 + layer * 17) * 0.55;
        drawTree(x, baseY, treeHeight * scale, layerColors[Math.min(layer, layerColors.length - 1)], i + layer * 13);
      }

      // mist band between layers
      var mist = ctx.createLinearGradient(0, baseY - treeHeight * 0.25, 0, baseY + 18);
      var mistAlpha = 0.16 - layer * 0.025;
      mist.addColorStop(0, 'rgba(200, 235, 222, 0)');
      mist.addColorStop(0.5, 'rgba(200, 235, 222, ' + Math.max(0.04, mistAlpha).toFixed(3) + ')');
      mist.addColorStop(1, 'rgba(200, 235, 222, 0)');
      ctx.fillStyle = mist;
      ctx.fillRect(0, baseY - treeHeight * 0.25, w, treeHeight * 0.25 + 18);
    }

    // ground fog
    var fog = ctx.createLinearGradient(0, h * 0.78, 0, h);
    fog.addColorStop(0, 'rgba(12, 26, 22, 0)');
    fog.addColorStop(1, 'rgba(8, 18, 15, 0.95)');
    ctx.fillStyle = fog;
    ctx.fillRect(0, h * 0.78, w, h * 0.22);

    if (props.fireflies) {
      for (var f = 0; f < 26; f += 1) {
        var fx = ((seeded(f * 5.3) * w + Math.sin(phase * 3 + f) * 60 + w) % w);
        var fy = h * (0.42 + seeded(f * 9.1) * 0.4) + Math.sin(phase * 4.2 + f * 2) * 18;
        var pulse = 0.35 + 0.65 * Math.abs(Math.sin(phase * 5 + f * 1.7));
        var glow = ctx.createRadialGradient(fx, fy, 0, fx, fy, 9);
        glow.addColorStop(0, 'rgba(255, 238, 140, ' + (0.85 * pulse).toFixed(3) + ')');
        glow.addColorStop(1, 'rgba(255, 238, 140, 0)');
        ctx.fillStyle = glow;
        ctx.beginPath();
        ctx.arc(fx, fy, 9, 0, Math.PI * 2);
        ctx.fill();
      }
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
    props = { mist: values.mist, depth: values.depth, fireflies: values.fireflies };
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
