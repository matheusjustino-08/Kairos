#!/usr/bin/env python3
"""
KAIROS Headless Blender Exporter (Mixamo / FBX / glTF -> KAIROS .glb)

Usage:
  blender --background --python tools/mixamo_to_glb.py -- \
    --base path/to/character.fbx \
    --anims path/to/animations_dir \
    --out mods/base/fighters/kuro/model.glb
"""

import argparse
import math
import os
import sys
from pathlib import Path

import bpy
from mathutils import Vector


def parse_args():
    argv = sys.argv
    if "--" in argv:
        argv = argv[argv.index("--") + 1 :]
    else:
        argv = []

    parser = argparse.ArgumentParser(
        description="Convert base character + animation folder into an optimized KAIROS .glb"
    )
    parser.add_argument("--base", required=True, help="Base character file (.fbx, .glb, .gltf)")
    parser.add_argument(
        "--anims",
        default=None,
        help="Optional directory containing individual animation clips (.fbx/.glb/.gltf)",
    )
    parser.add_argument("--out", required=True, help="Output destination .glb path")
    parser.add_argument(
        "--height",
        type=float,
        default=1.75,
        help="Target normalized height in meters (default: 1.75)",
    )
    parser.add_argument(
        "--max-tris",
        type=int,
        default=30000,
        help="Triangle budget threshold triggering automatic Decimate (default: 30000)",
    )
    parser.add_argument(
        "--yaw-deg",
        type=float,
        default=90.0,
        help="Blender Z rotation in degrees to align character front (-Y) to KAIROS +X (default: 90.0)",
    )
    return parser.parse_args(argv)


def import_asset(filepath: Path):
    ext = filepath.suffix.lower()
    if ext == ".fbx":
        bpy.ops.import_scene.fbx(
            filepath=str(filepath),
            use_anim=True,
            ignore_leaf_bones=False,
            automatic_bone_orientation=False,
        )
    elif ext in (".glb", ".gltf"):
        bpy.ops.import_scene.gltf(filepath=str(filepath))
    else:
        raise ValueError(f"Unsupported input format '{ext}' for {filepath}")


def remove_objects_and_orphans(objects_to_remove):
    for obj in list(objects_to_remove):
        if obj and obj.name in bpy.data.objects:
            bpy.data.objects.remove(obj, do_unlink=True)
    for block in (bpy.data.meshes, bpy.data.armatures, bpy.data.materials, bpy.data.images):
        for item in list(block):
            if item.users == 0:
                block.remove(item)


def compute_world_bounds(mesh_objects):
    min_v = Vector((float("inf"), float("inf"), float("inf")))
    max_v = Vector((float("-inf"), float("-inf"), float("-inf")))
    depsgraph = bpy.context.evaluated_depsgraph_get()
    found_any = False

    for obj in mesh_objects:
        eval_obj = obj.evaluated_get(depsgraph)
        me = eval_obj.to_mesh()
        if not me or len(me.vertices) == 0:
            if me:
                eval_obj.to_mesh_clear()
            continue
        found_any = True
        mw = obj.matrix_world
        for v in me.vertices:
            wp = mw @ v.co
            min_v.x = min(min_v.x, wp.x)
            min_v.y = min(min_v.y, wp.y)
            min_v.z = min(min_v.z, wp.z)
            max_v.x = max(max_v.x, wp.x)
            max_v.y = max(max_v.y, wp.y)
            max_v.z = max(max_v.z, wp.z)
        eval_obj.to_mesh_clear()

    if not found_any:
        return Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.0, 1.75))
    return min_v, max_v


def normalize_character_rig(armature_obj, mesh_objects, target_height: float, yaw_deg: float):
    # Ensure scene update before measuring bounds
    bpy.context.view_layer.update()
    roots = []
    if armature_obj is not None:
        roots.append(armature_obj)
    for obj in mesh_objects:
        if obj.parent is None and obj not in roots:
            roots.append(obj)

    min_v, max_v = compute_world_bounds(mesh_objects)
    current_h = max(max_v.z - min_v.z, 1e-4)
    scale_factor = target_height / current_h
    yaw_rad = math.radians(yaw_deg)

    for root in roots:
        root.scale = (
            root.scale.x * scale_factor,
            root.scale.y * scale_factor,
            root.scale.z * scale_factor,
        )
        root.rotation_mode = "XYZ"
        root.rotation_euler.z += yaw_rad

    bpy.context.view_layer.update()
    min_after, max_after = compute_world_bounds(mesh_objects)
    center_x = 0.5 * (min_after.x + max_after.x)
    center_y = 0.5 * (min_after.y + max_after.y)

    # Position feet flush on ground (Blender Z = 0 -> glTF Y = 0) centered on X/Y.
    for root in roots:
        root.location.x -= center_x
        root.location.y -= center_y
        root.location.z -= min_after.z

    bpy.context.view_layer.update()

    # For static rootless meshes (no armature), bake transforms cleanly into mesh data.
    if armature_obj is None:
        bpy.ops.object.select_all(action="DESELECT")
        for obj in mesh_objects:
            obj.select_set(True)
            bpy.context.view_layer.objects.active = obj
            bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)


def push_action_to_nla(armature_obj, action, track_name: str):
    if armature_obj is None or action is None:
        return
    action.name = track_name
    if armature_obj.animation_data is None:
        armature_obj.animation_data_create()
    track = armature_obj.animation_data.nla_tracks.new()
    track.name = track_name
    start_frame = int(math.floor(action.frame_range[0]))
    strip = track.strips.new(track_name, start_frame, action)
    strip.name = track_name
    armature_obj.animation_data.action = None


def count_total_triangles(mesh_objects) -> int:
    total = 0
    seen_data = set()
    for obj in mesh_objects:
        me = obj.data
        if me is None or me.name in seen_data:
            continue
        seen_data.add(me.name)
        me.calc_loop_triangles()
        total += len(me.loop_triangles)
    return total


def decimate_if_needed(mesh_objects, max_tris: int):
    total_tris = count_total_triangles(mesh_objects)
    print(f"[mixamo_to_glb] Measured triangles: {total_tris} (budget: {max_tris})")
    if total_tris <= max_tris or total_tris == 0:
        return total_tris

    ratio = max(min(float(max_tris) / float(total_tris), 1.0), 0.05)
    print(f"[mixamo_to_glb] Triangle budget exceeded -> applying Decimate ratio={ratio:.4f}")

    for obj in mesh_objects:
        if obj.type != "MESH" or obj.data is None:
            continue
        mod = obj.modifiers.new(name="KairosAutoDecimate", type="DECIMATE")
        mod.decimate_type = "COLLAPSE"
        mod.ratio = ratio
        mod.use_collapse_triangulate = True

        # Place Decimate before Armature modifier so skinning weights remain preserved cleanly.
        if len(obj.modifiers) > 1:
            bpy.context.view_layer.objects.active = obj
            while obj.modifiers[0].name != mod.name:
                bpy.ops.object.modifier_move_up(modifier=mod.name)

        if obj.data.shape_keys is None:
            bpy.ops.object.select_all(action="DESELECT")
            obj.select_set(True)
            bpy.context.view_layer.objects.active = obj
            bpy.ops.object.modifier_apply(modifier=mod.name)
        else:
            print(
                f"[mixamo_to_glb] Warning: {obj.name} has shape keys; keeping Decimate modifier unapplied."
            )

    final_tris = count_total_triangles(mesh_objects)
    print(f"[mixamo_to_glb] Post-Decimate triangles: {final_tris}")
    return final_tris


def main():
    args = parse_args()
    base_path = Path(args.base).resolve()
    out_path = Path(args.out).resolve()

    if not base_path.is_file():
        print(f"[mixamo_to_glb] ERROR: Base file not found: {base_path}", file=sys.stderr)
        sys.exit(1)

    bpy.ops.wm.read_factory_settings(use_empty=True)
    import_asset(base_path)

    armatures = [obj for obj in bpy.context.scene.objects if obj.type == "ARMATURE"]
    mesh_objects = [obj for obj in bpy.context.scene.objects if obj.type == "MESH"]
    base_armature = armatures[0] if armatures else None

    if not mesh_objects:
        print("[mixamo_to_glb] ERROR: Imported base asset has zero meshes.", file=sys.stderr)
        sys.exit(1)

    # Preserve any action bundled in the base file as an NLA strip first.
    if base_armature and base_armature.animation_data and base_armature.animation_data.action:
        base_act = base_armature.animation_data.action
        base_name = base_act.name or "idle"
        push_action_to_nla(base_armature, base_act, base_name)

    normalize_character_rig(base_armature, mesh_objects, args.height, args.yaw_deg)

    # Import extra animation clips from --anims folder onto base armature as NLA strips.
    imported_tracks = []
    if args.anims:
        anims_dir = Path(args.anims).resolve()
        if not anims_dir.is_dir():
            print(f"[mixamo_to_glb] ERROR: --anims directory not found: {anims_dir}", file=sys.stderr)
            sys.exit(1)

        clip_files = sorted(
            p
            for p in anims_dir.iterdir()
            if p.is_file() and p.suffix.lower() in (".fbx", ".glb", ".gltf")
        )
        for clip_path in clip_files:
            before_objs = set(bpy.data.objects)
            before_actions = set(bpy.data.actions)

            import_asset(clip_path)

            new_objs = [o for o in bpy.data.objects if o not in before_objs]
            new_actions = [a for a in bpy.data.actions if a not in before_actions]

            chosen_action = None
            for obj in new_objs:
                if obj.type == "ARMATURE" and obj.animation_data and obj.animation_data.action:
                    chosen_action = obj.animation_data.action
                    break
            if chosen_action is None and new_actions:
                chosen_action = max(
                    new_actions,
                    key=lambda a: float(a.frame_range[1] - a.frame_range[0]),
                )

            track_name = clip_path.stem
            if chosen_action is not None and base_armature is not None:
                push_action_to_nla(base_armature, chosen_action, track_name)
                imported_tracks.append(track_name)
            else:
                print(
                    f"[mixamo_to_glb] Warning: No usable Action found in animation file {clip_path.name}"
                )

            remove_objects_and_orphans(new_objs)
            for act in new_actions:
                if act is not chosen_action and act.users == 0:
                    bpy.data.actions.remove(act)

    # Delete non-renderable helper cameras/lights before export
    extra_helpers = [
        obj
        for obj in bpy.context.scene.objects
        if obj.type not in ("ARMATURE", "MESH")
    ]
    remove_objects_and_orphans(extra_helpers)

    final_tris = decimate_if_needed(mesh_objects, args.max_tris)

    out_path.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=str(out_path),
        export_format="GLB",
        export_yup=True,
        export_animations=True,
        export_nla_strips=True,
        export_skins=True,
        export_apply=False,
        export_lights=False,
        export_cameras=False,
    )

    bone_count = len(base_armature.data.bones) if base_armature else 0
    print(
        f"[mixamo_to_glb] Exported {out_path} | tris={final_tris} | bones={bone_count} | nla_tracks={len(imported_tracks)}"
    )


if __name__ == "__main__":
    main()
