'use strict';

const alignmentProperties = ['alignment', 'alignmentposition', 'alignmentx', 'alignmenty', 'alignmentz', 'alignmentfliph'];

function alignmentChanged(changed) {
	return alignmentProperties.some(key => changed.hasOwnProperty(key));
}

export function createWeatherController({ samples, triangles, meshId, firstDepthSample, weatherParticles, depthMaterial }) {
	const farZ = -700;
	const nearZ = 400;
	const depthStep = (nearZ - farZ) / (255 - firstDepthSample);
	const uvScale = 1 / 65535;
	const weather = [];
	let mesh;
	let meshData;
	let usesBakedTriangles;
	let geometryDirty = true;
	let cancelRefresh;

	function worldZ(sample) {
		return farZ + (sample - firstDepthSample) * depthStep;
	}

	// Split crossing faces in image space before projecting them. An edge going behind the eye
	// would otherwise stretch across unrelated pixels. Keep both sides for particle collisions.
	function splitAtNearPlane(camera, topLeftRay, right, down) {
		const nearScale = 5 / camera.distance; // Near distance of the matching perspective camera.
		const planeZ = camera.eye.z + nearScale * topLeftRay.z;
		const dx = nearScale * right.z;
		const dy = nearScale * down.z;
		if (planeZ + Math.min(0, dx) + Math.min(0, dy) >= nearZ ||
			planeZ + Math.max(0, dx) + Math.max(0, dy) <= farZ)
			return null;

		const offsets = [];
		for (let i = 0; i < samples.length; i += 3) {
			offsets.push(worldZ(samples[i + 2]) - (planeZ + (dx * samples[i] + dy * samples[i + 1]) * uvScale));
		}

		const points = samples.slice();
		const indices = [];
		const intersections = new Map();
		function intersect(a, b) {
			if (offsets[a] === 0)
				return a;

			if (offsets[b] === 0)
				return b;

			const key = Math.min(a, b) * offsets.length + Math.max(a, b);
			if (intersections.has(key))
				return intersections.get(key);

			const index = points.length / 3;
			const t = offsets[a] / (offsets[a] - offsets[b]);
			for (let j = 0; j < 3; ++j) {
				points.push(samples[a * 3 + j] + t * (samples[b * 3 + j] - samples[a * 3 + j]));
			}

			intersections.set(key, index);
			return index;
		}

		for (let i = 0; i < triangles.length; i += 3) {
			let a = triangles[i], b = triangles[i + 1], c = triangles[i + 2];
			if (Math.min(offsets[a], offsets[b], offsets[c]) >= 0 || Math.max(offsets[a], offsets[b], offsets[c]) <= 0) {
				indices.push(a, b, c);
				continue;
			}

			// Rotate the triangle so that a lies across the plane from b and c.
			if ((offsets[a] > 0) === (offsets[b] > 0))
				[a, b, c] = [c, a, b];
			else if ((offsets[a] > 0) === (offsets[c] > 0))
				[a, b, c] = [b, c, a];

			const ab = intersect(a, b);
			const ac = intersect(a, c);
			indices.push(a, ab, ac);
			if (ab !== b)
				indices.push(ab, b, c);

			if (ac !== c)
				indices.push(ab, c, ac);
		}

		return intersections.size ? { points, indices } : null;
	}

	function buildGeometry(camera) {
		const eye = camera.eye;
		const topLeftRay = camera.topLeft.subtract(eye);
		const right = camera.bottomRight.subtract(camera.bottomLeft);
		const down = camera.bottomLeft.subtract(camera.topLeft);
		const split = splitAtNearPlane(camera, topLeftRay, right, down);
		const points = split ? split.points : samples;
		const indices = split ? split.indices : triangles;
		const positions = [];
		const vertices = new Float32Array(points.length / 3 * 8);
		for (let i = 0; i < points.length; i += 3) {
			const u = points[i] * uvScale;
			const v = points[i + 1] * uvScale;
			const z = worldZ(points[i + 2]);
			const ray = topLeftRay.add(right.multiply(u)).add(down.multiply(v));
			const t = (z - eye.z) / ray.z;
			const position = new Vec3(eye.x + t * ray.x, eye.y + t * ray.y, z);
			vertices.set([position.x, position.y, position.z, 0, 0, 0, u, v], positions.length * 8);
			positions.push(position);
		}

		// Accumulate face normals after backprojection so lighting follows the reconstructed slopes.
		for (let i = 0; i < indices.length; i += 3) {
			const a = positions[indices[i]];
			const b = positions[indices[i + 1]];
			const c = positions[indices[i + 2]];
			const normal = b.subtract(a).cross(c.subtract(a));
			for (let j = i; j < i + 3; ++j) {
				const offset = indices[j] * 8 + 3;
				vertices[offset] += normal.x;
				vertices[offset + 1] += normal.y;
				vertices[offset + 2] += normal.z;
			}
		}

		for (let i = 3; i < vertices.length; i += 8) {
			const length = Math.hypot(vertices[i], vertices[i + 1], vertices[i + 2]);
			if (length > 0) {
				vertices[i] /= length;
				vertices[i + 1] /= length;
				vertices[i + 2] /= length;
			}
		}

		return { vertices, indices };
	}

	function rebuildMesh() {
		const camera = thisScene.getPerspectiveCanvas();
		if (!camera || !triangles.length || (!mesh && thisScene.getLayerByID(String(meshId))))
			return;

		const { vertices, indices } = buildGeometry(camera);
		const baked = indices === triangles;
		const shape = { vertexBuffer: vertices };
		if (!mesh || !baked || !usesBakedTriangles) {
			shape.vertexFormat = [IModelData.POSITION, IModelData.NORMAL, IModelData.UV];
			shape.indexBuffer = new Uint16Array(indices);
			shape.isVertexBufferDynamic = true;
			shape.isIndexBufferDynamic = !baked;
			shape.material = depthMaterial;
		}

		if (mesh) {
			if (shape.indexBuffer)
				meshData.replaceData(shape);
			else
				meshData.applyData(shape);
		} else {
			// The renderer culls this perspective layer against the flat wallpaper canvas before drawing it.
			const canvas = engine.canvasSize;
			meshData = thisScene.createModelData({
				retainTriangleData: true,
				boundingBoxMins: new Vec3(0, 0, farZ),
				boundingBoxMaxs: new Vec3(canvas.x, canvas.y, nearZ),
				shapes: [shape]
			});

			if (!meshData)
				return;

			mesh = thisScene.createLayer({
				id: meshId,
				name: 'Weather depth mesh',
				model: meshData,
				origin: new Vec3(),
				perspective: true,
				castshadow: false,
				reflected: false
			}, IScene.AFTER);

			if (!mesh) {
				thisScene.destroyModelData(meshData);
				meshData = null;
				return;
			}
		}

		usesBakedTriangles = baked;
		geometryDirty = false;
	}

	function removeLayer(layer) {
		if (layer && thisScene.getLayerIndex(layer) >= 0) {
			layer.visible = false;
			thisScene.destroyLayer(layer);
		}
	}

	function replaceWeatherLayer(effect) {
		const config = thisScene.getInitialLayerConfig(effect.layer);

		// Use the current property values for prewarm and keep their live bindings.
		const instance = config.instanceoverride;
		if (instance) {
			delete instance.id;
			if (instance.controlpointangle0 && instance.controlpointangle0.script) {
				const current = effect.copy || effect.layer;
				instance.controlpointangle0.value = current.instance.controlpointangle0.toString();
			}

			const properties = engine.userProperties;
			for (const key of ['count', 'size', 'colorn']) {
				const binding = instance[key];
				if (binding && typeof binding.user === 'string' && properties[binding.user] !== undefined) {
					const value = properties[binding.user];
					binding.value = key === 'colorn' ? value.toString() : value;
				}
			}
		}

		if (effect.collides) {
			config.particle = weatherParticles[config.qfx].colliding;

			const dependencies = config.dependencies || [];
			// Falling snow omits the depth collider, so its later model slots move up by one in this copy.
			if (config.qfx === 'snow') {
				for (const entry of dependencies) {
					if (entry && entry.type === 'collisionmodelstatic' && entry.index >= effect.collisionIndex)
						entry.index++;
				}
			}

			const target = dependencies.find(entry => entry && entry.type === 'collisionmodelstatic' && entry.index === effect.collisionIndex);
			if (target)
				target.id = meshId;
			else
				dependencies.push({ type: 'collisionmodelstatic', index: effect.collisionIndex, id: meshId });

			config.dependencies = dependencies;
		}

		delete config.qfx;
		delete config.qfxcollisionindex;
		const copy = thisScene.createLayer(config, thisScene.getLayerIndex(effect.layer) + 1);
		if (!copy)
			return;

		if (effect.sourceVisible === undefined)
			effect.sourceVisible = effect.layer.visible;

		effect.layer.visible = false;
		removeLayer(effect.copy);
		effect.copy = copy;
		effect.needsCopy = false;
	}

	function moveHierarchyNextTo(layer, anchor, after) {
		const from = thisScene.getLayerIndex(layer);
		const anchorIndex = thisScene.getLayerIndex(anchor);
		if (from < 0 || anchorIndex < 0)
			return anchor;

		const target = anchorIndex + (after ? 1 : 0) - (from < anchorIndex ? 1 : 0);
		if (from !== target)
			thisScene.sortLayer(layer, target);

		// sortLayer moves a single row. Keep the children with it in their existing order.
		let last = layer;
		for (const child of layer.getChildren())
			last = moveHierarchyNextTo(child, last, true);

		return last;
	}

	function refresh() {
		cancelRefresh = null;
		if (mesh && thisScene.getLayerIndex(mesh) < 0) {
			thisScene.destroyModelData(meshData);
			mesh = null;
			geometryDirty = true;
		}

		const enabled = weather.some(effect => effect.collides);
		if (enabled && geometryDirty)
			rebuildMesh();

		// An old controller's mesh can still be awaiting deletion during an editor script restart.
		const target = enabled && mesh ? thisScene.getLayerByID(String(meshId)) : null;
		const visible = !!mesh && target === mesh;
		if (enabled && mesh && !target)
			queueRefresh();

		if (mesh)
			mesh.visible = visible;

		let after = mesh || thisLayer;
		for (const effect of weather) {
			if (thisScene.getLayerIndex(effect.layer) < 0) {
				removeLayer(effect.copy);
				effect.copy = null;
				continue;
			}

			if (effect.copy && thisScene.getLayerIndex(effect.copy) < 0) {
				effect.copy = null;
				effect.layer.visible = effect.sourceVisible;
				effect.needsCopy = true;
			}

			if (effect.needsCopy && effect.collisionIndex !== undefined && (!effect.collides || visible))
				replaceWeatherLayer(effect);

			const layer = effect.transform || effect.copy || effect.layer;
			if (visible && !effect.collides) {
				moveHierarchyNextTo(layer, thisLayer, false);
			} else {
				after = moveHierarchyNextTo(layer, after, true);
			}
		}
	}

	function queueRefresh() {
		if (!cancelRefresh)
			cancelRefresh = engine.setTimeout(refresh, 0);
	}

	function invalidateGeometry() {
		geometryDirty = true;

		// Defer the rebuild until the updated camera projection is available.
		if (weather.some(effect => effect.collides))
			queueRefresh();
	}

	function init() {
		for (const layer of thisScene.enumerateLayers()) {
			if (layer === thisLayer || !('instance' in layer))
				continue;

			const config = thisScene.getInitialLayerConfig(layer);
			const particles = weatherParticles[config.qfx];
			if (particles && particles.colliding) {
				const property = config.qfx + 'imagecollisions';
				const collides = !!engine.userProperties[property];
				const collisionIndex = config.particle === particles.falling &&
					Number.isInteger(config.qfxcollisionindex) ? config.qfxcollisionindex : undefined;
				const parent = layer.getParent();
				const parentConfig = parent && thisScene.getInitialLayerConfig(parent);
				const transform = parentConfig && parentConfig.qfxparent === config.qfx && !parentConfig.parent ? parent : null;
				weather.push({ layer, transform, property, collisionIndex, collides, needsCopy: collides });
			}
		}

		if (weather.some(effect => effect.collides))
			queueRefresh();
	}

	function applyUserProperties(changed) {
		for (const effect of weather) {
			if (changed.hasOwnProperty(effect.property) && effect.collides !== changed[effect.property]) {
				effect.collides = changed[effect.property];
				effect.needsCopy = true;
				queueRefresh();
			}
		}

		if (alignmentChanged(changed))
			invalidateGeometry();
	}

	function resizeScreen() {
		invalidateGeometry();
	}

	function destroy() {
		if (cancelRefresh)
			cancelRefresh();

		for (const effect of weather) {
			removeLayer(effect.copy);
			if (effect.sourceVisible !== undefined && thisScene.getLayerIndex(effect.layer) >= 0)
				effect.layer.visible = effect.sourceVisible;
		}

		if (mesh) {
			removeLayer(mesh);
			thisScene.destroyModelData(meshData);
		}
	}

	return { init, applyUserProperties, resizeScreen, destroy };
}

export function createFogGeometryBuilder({ samples, triangles, sliverFaces, edgeDistances }) {
	const slivers = new Set(sliverFaces);
	const groundVertices = new Set(triangles);
	const edgeFadeWidth = 30;
	const maxProjectionHeight = 0.5;
	const maxSideOverhangInImageHeights = 0.5;

	// A ray crosses a shared vertical side from the prism on the eye's side into its farther neighbor.
	function sortFogPrisms(faces, positions, eye) {
		const edges = new Map();
		const prisms = faces.map((face, index) => {
			let depth = 0;
			for (let side = 0; side < 3; ++side) {
				const i = face[side], j = face[(side + 1) % 3];
				const a = positions[i], b = positions[j];
				// The reconstructed camera depth is proportional to the reciprocal of the encoded disparity.
				depth += 1 / (1 + samples[i * 3 + 2] / 255);
				// Faces wind clockwise in XZ. A negative cross puts the eye inside this edge.
				const dx = b.x - a.x, dz = b.z - a.z;
				const ex = eye.x - a.x, ez = eye.z - a.z;
				const eyeSide = dx * ez - dz * ex;
				// A side viewed edge-on has no projected area and gives no reliable ordering.
				if (eyeSide * eyeSide <= 1e-14 * (dx * dx + dz * dz) * (ex * ex + ez * ez))
					continue;

				const key = Math.min(i, j) * positions.length + Math.max(i, j);
				let adjacent = edges.get(key);
				if (!adjacent) {
					adjacent = [-1, -1];
					edges.set(key, adjacent);
				}

				const slot = eyeSide < 0 ? 1 : 0;
				adjacent[slot] = adjacent[slot] === -1 ? index : -2;
			}

			return { index, depth, pending: 0, nearer: [] };
		});

		for (const [far, near] of edges.values()) {
			// Boundaries, folds and non-manifold edges do not give an unambiguous draw order.
			if (far < 0 || near < 0)
				continue;

			prisms[far].nearer.push(prisms[near]);
			++prisms[near].pending;
		}

		prisms.sort((a, b) => b.depth - a.depth || a.index - b.index);
		// Each tree node holds the fewest unrendered predecessors below it. The leftmost
		// minimum is the farthest ready prism, or breaks the fewest constraints in a cycle.
		let base = 1;
		while (base < prisms.length)
			base *= 2;

		const removed = prisms.length + 1;
		const pending = new Int32Array(2 * base).fill(removed);
		for (let i = 0; i < prisms.length; ++i) {
			prisms[i].leaf = base + i;
			pending[base + i] = prisms[i].pending;
		}

		for (let i = base - 1; i > 0; --i)
			pending[i] = Math.min(pending[i * 2], pending[i * 2 + 1]);

		function setPending(i, value) {
			pending[i] = value;
			for (i >>= 1; i; i >>= 1)
				pending[i] = Math.min(pending[i * 2], pending[i * 2 + 1]);
		}

		const order = [];
		while (order.length < prisms.length) {
			let i = 1;
			while (i < base) {
				i *= 2;
				if (pending[i] > pending[i + 1])
					++i;
			}

			const prism = prisms[i - base];
			order.push(prism.index);
			setPending(i, removed);
			for (const near of prism.nearer) {
				if (pending[near.leaf] !== removed)
					setPending(near.leaf, pending[near.leaf] - 1);
			}
		}

		return order;
	}

	function buildFogPrisms(positions, floorField, farZ, invDepth, eye) {
		const stride = 18;
		const vertices = new Float32Array(triangles.length * 2 * stride);
		const faces = [];
		let vertexCount = 0;
		for (let i = 0; i < triangles.length; i += 3) {
			const face = [triangles[i], triangles[i + 1], triangles[i + 2]];
			const a = positions[face[0]];
			let ab = positions[face[1]].subtract(a), ac = positions[face[2]].subtract(a);
			const det = ab.z * ac.x - ab.x * ac.z;
			const maxEdgeSq = Math.max(ab.x * ab.x + ab.z * ab.z, ac.x * ac.x + ac.z * ac.z);
			if (Math.abs(det) <= 1e-7 * maxEdgeSq)
				continue;

			if (det < 0) {
				[face[1], face[2]] = [face[2], face[1]];
				[ab, ac] = [ac, ab];
			}

			faces.push(face);
			for (let corner = 0; corner < 6; ++corner) {
				const vi = face[corner % 3];
				const p = positions[vi];
				// Roof vertices sample their own field. Cycling the floor references gives each side triangle all three values.
				const ref = corner < 3 ? face[(corner + 2) % 3] : vi;
				const field = floorField[ref];
				vertices.set([p.x, p.y, p.z, ab.x, ab.y, ab.z, ac.x, ac.y, ac.z, invDepth,
					samples[ref * 3] / 65535, samples[ref * 3 + 1] / 65535, corner, (p.z - farZ) * invDepth,
					field.x, field.y, field.z, field.w], vertexCount++ * stride);
			}
		}

		if (!faces.length)
			return null;

		const indices = [];
		for (const index of sortFogPrisms(faces, positions, eye)) {
			const first = index * 6;
			// Inward winding lets the rasterizer select only exit faces for the current view.
			indices.push(first, first + 1, first + 2, first + 3, first + 5, first + 4);
			for (let side = 0; side < 3; ++side) {
				const left = first + side, right = first + (side + 1) % 3;
				indices.push(left, right + 3, right, left, left + 3, right + 3);
			}
		}

		return { vertices: vertices.subarray(0, vertexCount * stride), indices: new Uint16Array(indices) };
	}

	function limitProjection(corners, bottomY, margin) {
		function limitHeight() {
			const rows = corners.map(corner => corner.y);
			if (Math.max(...rows) - Math.min(...rows) <= maxProjectionHeight)
				return true;

			const topY = bottomY - maxProjectionHeight;
			for (const [far, near] of [[0, 3], [1, 2]]) {
				const a = corners[far], b = corners[near];
				const lo = Math.max(a.y, topY), hi = Math.min(b.y, bottomY);
				if (hi - lo <= 1e-8)
					return false;

				const slope = (b.x - a.x) / (b.y - a.y);
				corners[far] = new Vec2(a.x + (lo - a.y) * slope, lo);
				corners[near] = new Vec2(a.x + (hi - a.y) * slope, hi);
			}

			return true;
		}

		if (!limitHeight())
			return false;

		if (Math.min(corners[0].x, corners[3].x) >= -margin && Math.max(corners[1].x, corners[2].x) <= 1 + margin)
			return true;

		const farEdge = corners[1].subtract(corners[0]), nearEdge = corners[2].subtract(corners[3]);
		if (Math.min(farEdge.x, nearEdge.x) <= 1e-8)
			return false;

		const farSlope = farEdge.y / farEdge.x, nearSlope = nearEdge.y / nearEdge.x;
		for (const [far, near, border, outward] of [[0, 3, 0, -1], [1, 2, 1, 1]]) {
			const a = corners[far], b = corners[near], side = b.subtract(a);
			const farWeight = side.y - side.x * farSlope, nearWeight = side.y - side.x * nearSlope;
			if (Math.min(farWeight, nearWeight) <= 1e-8)
				return false;

			// Blend the fitted side line toward the image border until both ends fit the margin.
			// Every visible ground point lies inside both lines, so it remains inside the new side.
			const pull = Math.max(farWeight * (outward * (a.x - border) / margin - 1),
				nearWeight * (outward * (b.x - border) / margin - 1));
			if (pull <= 0)
				continue;

			function moveCorner(p, slope, weight) {
				const x = border + (p.x - border) * weight / (weight + pull);
				return new Vec2(x, p.y + (x - p.x) * slope);
			}

			corners[far] = moveCorner(a, farSlope, farWeight);
			corners[near] = moveCorner(b, nearSlope, nearWeight);
		}

		// Extending a tilted edge to the image border can change its vertical extent.
		return limitHeight();
	}

	function buildGroundGeometry(camera) {
		const eye = camera.eye;
		const topLeftRay = camera.topLeft.subtract(eye);
		const right = camera.bottomRight.subtract(camera.bottomLeft);
		const down = camera.bottomLeft.subtract(camera.topLeft);
		const farDistance = Math.max(camera.distance, 12);
		// Calibrate world Z against the full reconstruction volume, including depths absent from this image.
		let minZ = Infinity, maxZ = -Infinity;
		for (const ray of [topLeftRay, topLeftRay.add(right), topLeftRay.add(down), camera.bottomRight.subtract(eye)]) {
			for (const distance of [farDistance, farDistance * 0.5]) {
				const scale = distance / camera.distance;
				const z = eye.z + ray.z * scale;
				minZ = Math.min(minZ, z);
				maxZ = Math.max(maxZ, z);
			}
		}

		if (maxZ <= minZ)
			return null;

		const farZ = topLeftRay.z + (right.z + down.z) * 0.5 <= 0 ? minZ : maxZ;
		const nearZ = farZ === minZ ? maxZ : minZ;
		const invDepth = 1 / (nearZ - farZ);
		const positions = [];
		for (let i = 0; i < samples.length; i += 3) {
			const ray = topLeftRay.add(right.multiply(samples[i] / 65535)).add(down.multiply(samples[i + 1] / 65535));
			const distance = farDistance / (1 + samples[i + 2] / 255);
			positions.push(eye.add(ray.multiply(distance / camera.distance)));
		}

		let normalSum = new Vec3();
		let centerSum = new Vec3();
		let totalArea = 0;
		for (let i = 0; i < triangles.length; i += 3) {
			const a = positions[triangles[i]], b = positions[triangles[i + 1]], c = positions[triangles[i + 2]];
			const normal = b.subtract(a).cross(c.subtract(a));
			if (normal.y < 0 && slivers.has(i / 3))
				continue;

			const area = normal.length();
			centerSum = centerSum.add(a.add(b).add(c).multiply(area / 3));
			normalSum = normalSum.add(normal);
			totalArea += area;
		}

		if (totalArea <= 0)
			return null;

		const center = centerSum.divide(totalArea);
		const canvasNormal = right.cross(down);
		const canvasAreaSq = canvasNormal.lengthSqr();
		if (canvasAreaSq <= 0)
			return null;

		const canvasU = down.cross(canvasNormal).divide(canvasAreaSq);
		const canvasV = canvasNormal.cross(right).divide(canvasAreaSq);
		const canvasDistance = topLeftRay.dot(canvasNormal);
		function projectToCanvas(position) {
			const ray = position.subtract(eye);
			const depth = ray.dot(canvasNormal);
			if (depth * canvasDistance <= 0)
				return null;

			const hit = ray.multiply(canvasDistance / depth).subtract(topLeftRay);
			return new Vec2(hit.dot(canvasU), hit.dot(canvasV));
		}

		function fitFootprint(normal, nearEdge) {
			const tangent = right.subtract(normal.multiply(right.dot(normal)));
			if (tangent.lengthSqr() <= 0)
				return null;

			const axisU = tangent.normalize();
			let axisV = axisU.cross(normal);
			if (axisV.dot(nearEdge) < 0)
				axisV = axisV.multiply(-1);

			const planeDistance = normal.dot(center.subtract(eye));
			if (Math.abs(planeDistance) < 0.0001)
				return null;

			let minU = Infinity, minV = Infinity, maxU = -Infinity, maxV = -Infinity;
			let bottomY = -Infinity;
			for (const i of groundVertices) {
				const p = positions[i];
				const ray = p.subtract(eye);
				const q = normal.dot(ray) / planeDistance;
				if (q <= 0.0001)
					return null;

				const hit = eye.add(ray.divide(q)).subtract(center);
				const u = hit.dot(axisU), v = hit.dot(axisV);
				minU = Math.min(minU, u);
				minV = Math.min(minV, v);
				maxU = Math.max(maxU, u);
				maxV = Math.max(maxV, v);
				bottomY = Math.max(bottomY, samples[i * 3 + 1] / 65535);
			}

			const width = maxU - minU, height = maxV - minV;
			if (width <= 0 || height <= 0)
				return null;

			const corners = [];
			for (const [u, v] of [[minU, minV], [maxU, minV], [maxU, maxV], [minU, maxV]]) {
				const corner = projectToCanvas(center.add(axisU.multiply(u)).add(axisV.multiply(v)));
				if (!corner)
					return null;

				corners.push(corner);
			}

			const margin = maxSideOverhangInImageHeights * down.length() / right.length();
			if (!limitProjection(corners, bottomY, margin))
				return null;

			// Invert the final cursor quad. U vanishes on the left edge, V on the top, and U + V = Q on the diagonal.
			const [tl, tr, br, bl] = corners.map(p => topLeftRay.add(right.multiply(p.x)).add(down.multiply(p.y)));
			const leftEdge = bl.cross(tl), topEdge = tl.cross(tr), diagonal = tr.cross(bl);
			const uScale = leftEdge.dot(br), vScale = topEdge.dot(br), diagonalScale = diagonal.dot(br);
			if (Math.min(Math.abs(uScale), Math.abs(vScale), Math.abs(diagonalScale)) <= Math.abs(canvasDistance) * 1e-10)
				return null;

			const fieldU = leftEdge.divide(uScale), fieldV = topEdge.divide(vScale);
			const fieldQ = fieldU.add(fieldV).subtract(diagonal.divide(diagonalScale));
			if (Math.min(fieldQ.dot(tl), fieldQ.dot(tr), fieldQ.dot(bl)) <= 0)
				return null;

			const floorField = new Array(positions.length);
			for (const i of groundVertices) {
				const ray = positions[i].subtract(eye);
				const t = Math.min(1, edgeDistances[i] / edgeFadeWidth);
				floorField[i] = new Vec4(ray.dot(fieldU), ray.dot(fieldV), ray.dot(fieldQ), t * t * (3 - 2 * t));
			}

			return { floorField, corners };
		}

		const terrainFit = normalSum.lengthSqr() > 0 && fitFootprint(normalSum.normalize(), eye.subtract(center));
		// A patch can cross the horizon of the fitted ground plane. The canvas plane covers every visible patch.
		const fit = terrainFit || fitFootprint(canvasNormal.normalize(), down);
		if (!fit)
			return null;

		const mesh = buildFogPrisms(positions, fit.floorField, farZ, invDepth, eye);
		if (mesh)
			mesh.corners = fit.corners;

		return mesh;
	}

	return buildGroundGeometry;
}

export function createFogController(data) {
	const { triangles, simulationLayerId, groundMaterial } = data;
	const buildGroundGeometry = createFogGeometryBuilder(data);
	let ground;
	let modelData;
	let cancelRebuild;

	function removeGround() {
		if (ground && thisScene.getLayerIndex(ground) >= 0) {
			ground.visible = false;
			thisScene.destroyLayer(ground);
		}

		if (modelData)
			thisScene.destroyModelData(modelData);

		ground = null;
		modelData = null;
	}

	function getSimulationEffect() {
		const simulation = thisScene.getLayerByID(simulationLayerId);
		return simulation && simulation.getEffect(0);
	}

	function setCursorInteraction(effect) {
		if (!effect)
			return;

		const { reactivefoginteractive: enabled = true, reactivefogcursorinfluence: strength = 0.4 } = engine.userProperties;
		effect.setMaterialProperty('cursorinfluence', enabled ? strength : 0);
	}

	function rebuildGround() {
		cancelRebuild = null;
		const effect = getSimulationEffect();
		const camera = thisScene.getPerspectiveCanvas();
		const mesh = effect && camera && camera.distance > 0 ? buildGroundGeometry(camera) : null;
		if (!mesh) {
			removeGround();
			return;
		}

		setCursorInteraction(effect);
		for (let i = 0; i < mesh.corners.length; ++i)
			effect.setMaterialProperty('point' + i, mesh.corners[i]);

		removeGround();
		const canvas = engine.canvasSize;
		modelData = thisScene.createModelData({
			boundingBoxMins: new Vec3(0, 0, 0),
			boundingBoxMaxs: new Vec3(canvas.x, canvas.y, 0),
			shapes: [{
				vertexFormat: [IModelData.POSITION, IModelData.NORMAL, IModelData.TANGENT_SIGNED, IModelData.UV_VEC4, IModelData.COLOR],
				vertexBuffer: mesh.vertices,
				indexBuffer: mesh.indices,
				material: groundMaterial
			}]
		});

		if (!modelData)
			return;

		ground = thisScene.createLayer({
			name: 'Reactive fog volume',
			model: modelData,
			origin: new Vec3(),
			perspective: true,
			castshadow: false,
			reflected: false
		}, IScene.AFTER);

		if (!ground)
			removeGround();
	}

	function queueRebuild() {
		if (triangles.length && !cancelRebuild)
			cancelRebuild = engine.setTimeout(rebuildGround, 0);
	}

	function init(value) {
		queueRebuild();
		return value;
	}

	function applyUserProperties(changed) {
		if (alignmentChanged(changed))
			queueRebuild();

		if (changed.hasOwnProperty('reactivefoginteractive') || changed.hasOwnProperty('reactivefogcursorinfluence'))
			setCursorInteraction(getSimulationEffect());
	}

	function resizeScreen() {
		queueRebuild();
	}

	function destroy() {
		if (cancelRebuild)
			cancelRebuild();

		removeGround();
	}

	return { init, applyUserProperties, resizeScreen, destroy };
}

export function applyLightDensity(changedUserProperties) {
	if (changedUserProperties.hasOwnProperty('lightdensity')) {
		thisObject.colorwexponent = 1 + (1.0 - changedUserProperties.lightdensity) * 0.5;
	}
}

export function applyRainAngle(changed) {
	if (changed.hasOwnProperty('rainangle')) {
		const angles = thisLayer.angles;
		angles.z = changed.rainangle;
		thisLayer.angles = angles;
	}
}

export function applyRainDepth(changed) {
	if (!changed.hasOwnProperty('raindepth'))
		return;

	const pitch = changed.raindepth * Math.PI / 180;
	const parent = thisLayer.getParent();
	const scale = parent ? parent.scale.y : 1;
	// The emitter stays level. Compensate for its XY scale when aiming the velocity.
	const angles = thisLayer.instance.controlpointangle0;
	angles.x = Math.atan2(scale * Math.sin(pitch), Math.cos(pitch));
	thisLayer.instance.controlpointangle0 = angles;
}
