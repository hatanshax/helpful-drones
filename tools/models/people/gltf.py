"""Writes glTF 2.0 with separate buffer and textures. Points and turns come in Blender's axes and leave y-up."""
import hashlib
import json
from pathlib import Path

import numpy as np

COMPONENT = {'f4': 5126, 'u2': 5123, 'i2': 5122, 'u1': 5121, 'u4': 5125}
WIDTH = {1: 'SCALAR', 2: 'VEC2', 3: 'VEC3', 4: 'VEC4', 16: 'MAT4'}


def y_up(points):
    """x forward, y left, z up  →  x forward, y up, z right."""
    points = np.asarray(points)
    return np.stack([points[..., 0], points[..., 2], -points[..., 1]], -1)


class Gltf:
    def __init__(self, generator):
        self.tree = {'asset': {'version': '2.0', 'generator': generator}, 'scene': 0, 'scenes': [{'nodes': []}], 'nodes': []}
        self.blob = bytearray()

    def add(self, kind, item):
        self.tree.setdefault(kind, []).append(item)
        return len(self.tree[kind]) - 1

    def data(self, array, code, target=None, normalized=False, bounds=False):
        """Stores an array and returns its accessor."""
        array = np.asarray(array)
        array = array.reshape(len(array), -1)
        packed = np.ascontiguousarray(array, dtype='<' + code)
        stride = packed.shape[1] * packed.itemsize
        if target == 34962 and stride % 4:
            raise ValueError('vertex data must be aligned to four bytes')
        self.blob += b'\0' * (-len(self.blob) % 4)
        view = {'buffer': 0, 'byteOffset': len(self.blob), 'byteLength': packed.nbytes}
        if target:
            view['target'] = target
        self.blob += packed.tobytes()
        item = {'bufferView': self.add('bufferViews', view), 'componentType': COMPONENT[code], 'count': len(packed),
                'type': WIDTH[packed.shape[1]]}
        if normalized:
            item['normalized'] = True
        if bounds:
            item['min'], item['max'] = packed.min(0).tolist(), packed.max(0).tolist()
        return self.add('accessors', item)

    def node(self, name, parent=None, **fields):
        index = self.add('nodes', {'name': name, **fields})
        if parent is None:
            self.tree['scenes'][0]['nodes'].append(index)
        else:
            self.tree['nodes'][parent].setdefault('children', []).append(index)
        return index

    def hide(self, node):
        """The node is there but not shown until somebody makes it visible."""
        self.tree['nodes'][node].setdefault('extensions', {})['KHR_node_visibility'] = {'visible': False}
        self._uses('KHR_node_visibility')

    def single_root(self):
        """The first node becomes the root of the scene in Godot, instead of a child of an empty one."""
        self._uses('GODOT_single_root')

    def _uses(self, extension, required=False):
        for field in ('extensionsUsed',) + (('extensionsRequired',) if required else ()):
            if extension not in self.tree.setdefault(field, []):
                self.tree[field].append(extension)

    def texture(self, uri):
        for i, image in enumerate(self.tree.get('images', [])):
            if image['uri'] == uri:
                return {'index': i}
        kind = {'jpg': 'image/jpeg', 'png': 'image/png', 'webp': 'image/webp'}[uri.rsplit('.', 1)[1]]
        if not self.tree.get('samplers'):
            self.add('samplers', {'magFilter': 9729, 'minFilter': 9987, 'wrapS': 10497, 'wrapT': 10497})
        source = self.add('images', {'uri': uri, 'mimeType': kind})
        texture = {'sampler': 0, 'source': source}
        if kind == 'image/webp':
            texture = {'sampler': 0, 'extensions': {'EXT_texture_webp': {'source': source}}}
            self._uses('EXT_texture_webp', required=True)
        return {'index': self.add('textures', texture)}

    def material(self, name, color=None, normal=None, arm=None, tint=(1, 1, 1, 1), rough=1.0, metal=1.0, cutoff=None, blend=False,
                 both_sides=False):
        surface = {'baseColorFactor': list(tint), 'roughnessFactor': rough, 'metallicFactor': metal}
        item = {'name': name, 'pbrMetallicRoughness': surface}
        if color:
            surface['baseColorTexture'] = self.texture(color)
        if arm:
            surface['metallicRoughnessTexture'] = self.texture(arm)
            item['occlusionTexture'] = self.texture(arm)
        if normal:
            item['normalTexture'] = self.texture(normal)
        if cutoff is not None:
            item.update(alphaMode='MASK', alphaCutoff=cutoff)
        if blend:
            item['alphaMode'] = 'BLEND'
        if both_sides:
            item['doubleSided'] = True
        return self.add('materials', item)

    def surface(self, material, points, normals, uvs, triangles, joints=None, weights=None):
        """One primitive; its vertices are already unique in place, normal and uv."""
        attributes = {'POSITION': self.data(y_up(points), 'f4', 34962, bounds=True),
                      'NORMAL': self.data(y_up(normals), 'f4', 34962),
                      'TEXCOORD_0': self.data(uvs, 'f4', 34962)}
        if joints is not None:
            attributes['JOINTS_0'] = self.data(joints, 'u1', 34962)
            attributes['WEIGHTS_0'] = self.data(whole(weights), 'u1', 34962, normalized=True)
        code = 'u2' if len(points) < 65535 else 'u4'
        return {'attributes': attributes, 'indices': self.data(np.ravel(triangles), code, 34963), 'material': material}

    def save(self, path):
        path = Path(path)
        self.tree['buffers'] = [{'uri': path.stem + '.bin', 'byteLength': len(self.blob)}]
        # Godot imports again when the .gltf has changed; it does not look at the .bin
        self.tree['asset']['extras'] = {'bin': hashlib.sha1(self.blob).hexdigest()}
        path.with_suffix('.bin').write_bytes(self.blob)
        path.with_suffix('.gltf').write_text(json.dumps(self.tree, ensure_ascii=False, separators=(',', ':')) + '\n')


def whole(weights):
    """Weights as bytes that add up to exactly 255."""
    steps = np.floor(weights * 255 + 0.5).astype(int)
    rows = np.arange(len(steps))
    steps[rows, np.argmax(steps, 1)] += 255 - steps.sum(1)
    return steps
