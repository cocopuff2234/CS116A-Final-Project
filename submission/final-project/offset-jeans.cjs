// Reproduce the hero's outward offset without changing the original Blender export.
const fs = require('node:fs');

const [, , input, output] = process.argv;
if (!input || !output || input === output) {
  throw new Error('Usage: node offset-jeans.cjs input.obj new-output.obj');
}
const lines = fs.readFileSync(input, 'utf8').split(/\r?\n/);
const positions = lines
  .filter(line => line.startsWith('v '))
  .map(line => line.trim().split(/\s+/).slice(1).map(Number));
const normals = positions.map(() => [0, 0, 0]);
for (const line of lines) {
  if (!line.startsWith('f ')) continue;
  const ids = line.trim().split(/\s+/).slice(1).map(corner => Number(corner.split('/')[0]) - 1);
  if (ids.length !== 3 || ids.some(index => !positions[index])) {
    throw new Error('Expected a triangulated Blender OBJ with positive vertex indices');
  }
  const [a, b, c] = ids.map(index => positions[index]);
  const [x, y, z] = b.map((value, axis) => value - a[axis]);
  const [u, v, w] = c.map((value, axis) => value - a[axis]);
  const faceNormal = [y * w - z * v, z * u - x * w, x * v - y * u];
  for (const index of ids) {
    for (let axis = 0; axis < 3; axis++) normals[index][axis] += faceNormal[axis];
  }
}
let index = 0;
const displaced = lines.map(line => {
  if (!line.startsWith('v ')) return line;
  const normal = normals[index];
  const length = Math.hypot(...normal);
  const vertex = positions[index++];
  return 'v ' + vertex.map((value, axis) =>
    (value + (length ? 0.012 * normal[axis] / length : 0)).toFixed(7)
  ).join(' ');
});
fs.writeFileSync(output, displaced.join('\n'), { flag: 'wx' });
