"""Generate Horizon definitions for all remaining non-experimental Create: Loconautics blocks & items.
Strictly respects license:
- Code & data (recipes, loot tables, tags): MIT (Lycoris)
- Textures, models, lang: All Rights Reserved -> loaded at runtime via [[jar]] (loconautics-0.1.5BETA.jar)
  Only thin Horizon block/item JSONs and parent-only texture-override wrappers are generated here.
"""
import json, os, zipfile, tomllib
from pathlib import Path

REPO = Path(r"C:\Users\skrdm\Downloads\create mod on horizon\addon-repos\horizon-loconautics")
SRC = Path(r"C:\Users\skrdm\Downloads\create mod on horizon\addon-sources\Create-Loconautics")

DYES = [
    "white", "light_gray", "gray", "black", "brown", "red", "orange", "yellow",
    "lime", "green", "cyan", "light_blue", "blue", "purple", "magenta", "pink",
]
COLORS_WITH_IND = DYES + ["industrial"]

def write_json(path: Path, obj):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, indent=2) + "\n", encoding="utf-8")

def normalize_loot(obj):
    if isinstance(obj, dict):
        out = {}
        for k, v in obj.items():
            if k == "condition":
                out["type"] = v
            elif k == "function":
                out["type"] = v
            else:
                out[k] = normalize_loot(v)
        return out
    elif isinstance(obj, list):
        return [normalize_loot(x) for x in obj]
    return obj

def simple_drop_loot(block_id: str):
    return {
        "type": "minecraft:block",
        "pools": [{
            "rolls": 1,
            "bonus_rolls": 0,
            "entries": [{"type": "minecraft:item", "name": f"loconautics:{block_id}"}],
            "conditions": [{"type": "minecraft:survives_explosion"}]
        }]
    }

def metal_block(state_props=None, default_state=None, light=None, occludes=False, shapes=None):
    b = {
        "template": "minecraft:stone",
        "properties": {
            "map_color": 6,
            "hardness": 3.5,
            "explosion_resistance": 3.5,
            "requires_tool": True,
            "sounds": "minecraft:netherite_block",
            "occludes": occludes,
        },
    }
    if state_props:
        b["state_properties"] = state_props
    if default_state:
        b["default_state"] = default_state
    if light is not None:
        if isinstance(light, int):
            b["properties"]["light_level"] = light
        else:
            b["state_light"] = light
    if shapes:
        b["shapes"] = shapes
    return b

FACING_6 = {"type": "enum", "values": ["down", "east", "north", "south", "up", "west"]}
FACING_4 = {"type": "enum", "values": ["east", "north", "south", "west"]}
PLACEMENT_3 = {"type": "enum", "values": ["bottom", "center", "top"]}
FACE_3 = {"type": "enum", "values": ["ceiling", "floor", "wall"]}
BOOL = {"type": "boolean"}

def main():
    toml = tomllib.loads((REPO / "horizon-mod.toml").read_text(encoding="utf-8"))
    sha = toml["jar"][0]["sha512"]
    jar_path = Path(os.environ["APPDATA"]) / "horizon/instances/create-tests-bot3/jars" / f"{sha}.jar"
    with zipfile.ZipFile(jar_path) as z:
        jar_names = set(z.namelist())
        def jar_json(rel):
            return json.loads(z.read(rel))

        new_blocks = []
        new_items = []

        # 1. Single-color non-experimental blocks (blockstates & models already in 0.1.5 jar!)
        singles = {
            "turntable_bearing": metal_block(
                {"assembled": BOOL, "facing": FACING_6, "powered": BOOL},
                {"assembled": "false", "facing": "up", "powered": "false"},
            ),
            "bearing_axle": metal_block(
                {"facing": FACING_4},
                {"facing": "north"},
            ),
            "turntable_plate": metal_block(
                {"facing": FACING_6},
                {"facing": "up"},
            ),
            "knuckle": metal_block(
                {"connected": BOOL, "facing": FACING_4, "placement": PLACEMENT_3},
                {"connected": "false", "facing": "north", "placement": "center"},
            ),
            "copycat_headstock": metal_block(
                {"facing": FACING_6, "placement": PLACEMENT_3, "spin": FACING_4},
                {"facing": "north", "placement": "center", "spin": "north"},
            ),
            "copycat_light": metal_block(light=15),
            "locomotive_gauge": metal_block(
                {
                    "face": FACE_3, "facing": FACING_4,
                    "slot_bottom_left": BOOL, "slot_bottom_right": BOOL,
                    "slot_top_left": BOOL, "slot_top_right": BOOL,
                },
                {
                    "face": "wall", "facing": "north",
                    "slot_bottom_left": "false", "slot_bottom_right": "false",
                    "slot_top_left": "false", "slot_top_right": "false",
                },
            ),
            "hose_connector": metal_block(
                {"facing": FACING_6},
                {"facing": "north"},
            ),
            "hose_nozzle": metal_block(
                {"powered": BOOL},
                {"powered": "false"},
            ),
            "hose_winch": metal_block(
                {"axis_along_first": BOOL, "facing": FACING_6, "has_coil": BOOL, "powered": BOOL},
                {"axis_along_first": "false", "facing": "north", "has_coil": "false", "powered": "false"},
            ),
        }

        for bid, bdef in singles.items():
            write_json(REPO / f"data/loconautics/horizon/block/{bid}.json", bdef)
            write_json(REPO / f"data/loconautics/loot_table/blocks/{bid}.json", simple_drop_loot(bid))
            if f"assets/loconautics/models/item/{bid}.json" in jar_names:
                write_json(REPO / f"assets/loconautics/items/{bid}.json", {
                    "model": {"type": "minecraft:model", "model": f"loconautics:item/{bid}"}
                })
                new_blocks.append(bid)
            else:
                # turntable_plate has no separate item model; use block model
                write_json(REPO / f"assets/loconautics/items/{bid}.json", {
                    "model": {"type": "minecraft:model", "model": f"loconautics:block/turntable/plate"}
                })

        # 2. Colored non-experimental block families
        # Inspect red models in jar to know exact texture keys for thin parent-only overrides!
        def tex_keys_of(model_rel):
            m = jar_json(f"assets/loconautics/models/{model_rel}.json")
            return m.get("textures", {})

        # Helper to build recolored texture override dict from a red model
        def recolor_textures(red_textures: dict, color: str):
            out = {}
            for k, v in red_textures.items():
                if "/red/" in v:
                    out[k] = v.replace("/red/", f"/{color}/")
                elif v.endswith("/red"):
                    out[k] = v[:-4] + f"/{color}"
            return out

        def rewrite_bs(bs_obj, old_sub, new_sub):
            s = json.dumps(bs_obj).replace(old_sub, new_sub)
            return json.loads(s)

        # 2a. analog_controller (16 dyes)
        red_ac_bs = jar_json("assets/loconautics/blockstates/red_analog_controller.json")
        red_ac_tex = tex_keys_of("block/analogcontroller/red/controller")
        red_ac_item_tex = tex_keys_of("item/red_analog_controller")
        for c in DYES:
            bid = f"{c}_analog_controller"
            write_json(REPO / f"data/loconautics/horizon/block/{bid}.json", metal_block({"facing": FACING_4}, {"facing": "north"}))
            write_json(REPO / f"data/loconautics/loot_table/blocks/{bid}.json", simple_drop_loot(bid))
            write_json(REPO / f"assets/loconautics/items/{bid}.json", {
                "model": {"type": "minecraft:model", "model": f"loconautics:item/{bid}"}
            })
            if c != "red":
                write_json(REPO / f"assets/loconautics/blockstates/{bid}.json", rewrite_bs(red_ac_bs, "/red/", f"/{c}/"))
                write_json(REPO / f"assets/loconautics/models/block/analogcontroller/{c}/controller.json", {
                    "parent": "loconautics:block/analogcontroller/red/controller",
                    "textures": recolor_textures(red_ac_tex, c),
                })
                write_json(REPO / f"assets/loconautics/models/item/{bid}.json", {
                    "parent": "loconautics:item/red_analog_controller",
                    "textures": recolor_textures(red_ac_item_tex, c),
                })
            new_blocks.append(bid)

        # 2b. buffer (16 dyes)
        red_buf_bs = jar_json("assets/loconautics/blockstates/red_buffer.json")
        red_buf_parts = ["head", "rod", "sleeve", "item"]
        red_buf_tex = {p: tex_keys_of(f"block/buffer/red/{p}") for p in red_buf_parts if f"assets/loconautics/models/block/buffer/red/{p}.json" in jar_names}
        for c in DYES:
            bid = f"{c}_buffer"
            write_json(REPO / f"data/loconautics/horizon/block/{bid}.json", metal_block(
                {"facing": FACING_4, "placement": PLACEMENT_3},
                {"facing": "north", "placement": "center"},
            ))
            write_json(REPO / f"data/loconautics/loot_table/blocks/{bid}.json", simple_drop_loot(bid))
            write_json(REPO / f"assets/loconautics/items/{bid}.json", {
                "model": {"type": "minecraft:model", "model": f"loconautics:item/{bid}"}
            })
            if c != "red":
                write_json(REPO / f"assets/loconautics/blockstates/{bid}.json", rewrite_bs(red_buf_bs, "/red/", f"/{c}/"))
                for p, t in red_buf_tex.items():
                    write_json(REPO / f"assets/loconautics/models/block/buffer/{c}/{p}.json", {
                        "parent": f"loconautics:block/buffer/red/{p}",
                        "textures": recolor_textures(t, c),
                    })
                write_json(REPO / f"assets/loconautics/models/item/{bid}.json", {
                    "parent": f"loconautics:block/buffer/{c}/item",
                })
            new_blocks.append(bid)

        # 2c. dashboard (16 dyes)
        red_dash_bs = jar_json("assets/loconautics/blockstates/red_dashboard.json")
        dash_parts = ["block", "single", "start", "middle", "end"]
        red_dash_tex = {p: tex_keys_of(f"block/dashboard/red/{p}") for p in dash_parts if f"assets/loconautics/models/block/dashboard/red/{p}.json" in jar_names}
        for c in DYES:
            bid = f"{c}_dashboard"
            write_json(REPO / f"data/loconautics/horizon/block/{bid}.json", metal_block({"facing": FACING_4}, {"facing": "north"}))
            write_json(REPO / f"data/loconautics/loot_table/blocks/{bid}.json", simple_drop_loot(bid))
            write_json(REPO / f"assets/loconautics/items/{bid}.json", {
                "model": {"type": "minecraft:model", "model": f"loconautics:item/{bid}"}
            })
            if c != "red":
                write_json(REPO / f"assets/loconautics/blockstates/{bid}.json", rewrite_bs(red_dash_bs, "/red/", f"/{c}/"))
                for p, t in red_dash_tex.items():
                    write_json(REPO / f"assets/loconautics/models/block/dashboard/{c}/{p}.json", {
                        "parent": f"loconautics:block/dashboard/red/{p}",
                        "textures": recolor_textures(t, c),
                    })
                write_json(REPO / f"assets/loconautics/models/item/{bid}.json", {
                    "parent": f"loconautics:block/dashboard/{c}/single",
                })
            new_blocks.append(bid)

        # 2d. headlights: small, medium, big, double (16 dyes) — use facing + lit for proper placement & light!
        for size in ["small", "medium", "big", "double"]:
            red_hl_tex = tex_keys_of(f"block/headlight/red/{size}")
            red_hl_item_tex = tex_keys_of(f"block/headlight/red/{size}_item") if f"assets/loconautics/models/block/headlight/red/{size}_item.json" in jar_names else red_hl_tex
            for c in DYES:
                bid = f"{c}_{size}_headlight"
                write_json(REPO / f"data/loconautics/horizon/block/{bid}.json", metal_block(
                    {"facing": FACING_6, "powered": BOOL},
                    {"facing": "north", "powered": "true"},
                    light={"properties": ["powered"], "values": {"true": 15, "false": 0}},
                ))
                write_json(REPO / f"data/loconautics/loot_table/blocks/{bid}.json", simple_drop_loot(bid))
                write_json(REPO / f"assets/loconautics/items/{bid}.json", {
                    "model": {"type": "minecraft:model", "model": f"loconautics:item/{bid}"}
                })
                # Give every headlight (including red!) a directional blockstate using its real 3D model instead of particle-only!
                write_json(REPO / f"assets/loconautics/blockstates/{bid}.json", {
                    "variants": {
                        "facing=north": {"model": f"loconautics:block/headlight/{c}/{size}"},
                        "facing=east": {"model": f"loconautics:block/headlight/{c}/{size}", "y": 90},
                        "facing=south": {"model": f"loconautics:block/headlight/{c}/{size}", "y": 180},
                        "facing=west": {"model": f"loconautics:block/headlight/{c}/{size}", "y": 270},
                        "facing=up": {"model": f"loconautics:block/headlight/{c}/{size}", "x": 270},
                        "facing=down": {"model": f"loconautics:block/headlight/{c}/{size}", "x": 90},
                    }
                })
                if c != "red":
                    write_json(REPO / f"assets/loconautics/models/block/headlight/{c}/{size}.json", {
                        "parent": f"loconautics:block/headlight/red/{size}",
                        "textures": recolor_textures(red_hl_tex, c),
                    })
                    write_json(REPO / f"assets/loconautics/models/block/headlight/{c}/{size}_item.json", {
                        "parent": f"loconautics:block/headlight/red/{size}_item",
                        "textures": recolor_textures(red_hl_item_tex, c),
                    })
                    write_json(REPO / f"assets/loconautics/models/item/{bid}.json", {
                        "parent": f"loconautics:block/headlight/{c}/{size}_item",
                    })
                new_blocks.append(bid)

        # 2e. nozzle_socket (17 colors: 16 dyes + industrial)
        red_ns_tex = tex_keys_of("block/hatch/red/base")
        red_ns_item_tex = tex_keys_of("block/hatch/red/item")
        for c in COLORS_WITH_IND:
            bid = f"{c}_nozzle_socket"
            write_json(REPO / f"data/loconautics/horizon/block/{bid}.json", metal_block({"facing": FACING_6}, {"facing": "up"}))
            write_json(REPO / f"data/loconautics/loot_table/blocks/{bid}.json", simple_drop_loot(bid))
            write_json(REPO / f"assets/loconautics/items/{bid}.json", {
                "model": {"type": "minecraft:model", "model": f"loconautics:item/{bid}"}
            })
            if c != "red":
                write_json(REPO / f"assets/loconautics/blockstates/{bid}.json", {
                    "variants": {"": {"model": f"loconautics:block/hatch/{c}/base"}}
                })
                write_json(REPO / f"assets/loconautics/models/block/hatch/{c}/base.json", {
                    "parent": "loconautics:block/hatch/red/base",
                    "textures": recolor_textures(red_ns_tex, c),
                })
                write_json(REPO / f"assets/loconautics/models/block/hatch/{c}/item.json", {
                    "parent": "loconautics:block/hatch/red/item",
                    "textures": recolor_textures(red_ns_item_tex, c),
                })
                write_json(REPO / f"assets/loconautics/models/item/{bid}.json", {
                    "parent": f"loconautics:block/hatch/{c}/item",
                })
            new_blocks.append(bid)

        # 3. Non-experimental items
        plain_items = [
            ("locomotive_valve", 64),
            ("steel_cable", 64),
            ("hose", 16),
            ("power_coupling", 64),
            ("creative_train_relocator", 1),
        ]
        for iid, stack in plain_items:
            write_json(REPO / f"data/loconautics/horizon/item/{iid}.json", {"max_stack_size": stack})
            write_json(REPO / f"assets/loconautics/items/{iid}.json", {
                "model": {"type": "minecraft:model", "model": f"loconautics:item/{iid}"}
            })
            new_items.append(iid)

        # Colored conductor hats & goggles (16 dyes)
        red_hat_tex = tex_keys_of("item/red_conductors_hat")
        red_gog_tex = tex_keys_of("item/red_conductors_goggles")
        for c in DYES:
            for suffix, red_tex in [("conductors_hat", red_hat_tex), ("conductors_goggles", red_gog_tex)]:
                iid = f"{c}_{suffix}"
                write_json(REPO / f"data/loconautics/horizon/item/{iid}.json", {"max_stack_size": 1})
                write_json(REPO / f"assets/loconautics/items/{iid}.json", {
                    "model": {"type": "minecraft:model", "model": f"loconautics:item/{iid}"}
                })
                if c != "red":
                    write_json(REPO / f"assets/loconautics/models/item/{iid}.json", {
                        "parent": f"loconautics:item/red_{suffix}",
                        "textures": recolor_textures(red_tex, c),
                    })
                new_items.append(iid)

        # 4. Copy MIT recipes for new blocks/items (stripping experimental / neoforge:conditions)
        all_known = (
            {f.stem for f in (REPO / "data/loconautics/horizon/block").glob("*.json")}
            | {f.stem for f in (REPO / "data/loconautics/horizon/item").glob("*.json")}
        )
        recipe_count = 0
        for rec_dir in [SRC / "src/main/resources/data/loconautics/recipe", SRC / "src/generated/resources/data/loconautics/recipe"]:
            if not rec_dir.exists():
                continue
            for rf in rec_dir.rglob("*.json"):
                try:
                    data = json.loads(rf.read_text(encoding="utf-8"))
                except Exception:
                    continue
                res = data.get("result")
                if isinstance(res, dict):
                    rid = res.get("id", "")
                elif isinstance(res, list) and res and isinstance(res[0], dict):
                    rid = res[0].get("id", "")
                else:
                    rid = ""
                if rid.startswith("loconautics:") and rid.split(":", 1)[1] not in all_known:
                    continue
                data.pop("neoforge:conditions", None)
                rel = rf.relative_to(rec_dir)
                out_f = REPO / "data/loconautics/recipe" / rel
                if not out_f.exists():
                    write_json(out_f, data)
                    recipe_count += 1

        # 5. Update creative tab
        tab_path = REPO / "data/loconautics/horizon/creative_tab/loconautics.json"
        if tab_path.exists():
            tab = json.loads(tab_path.read_text(encoding="utf-8"))
        else:
            tab = {"title": "itemGroup.loconautics.main", "icon": "loconautics:transmission", "items": []}
        existing = set(tab.get("items", []))
        for x in new_blocks + new_items:
            full = f"loconautics:{x}"
            if full not in existing:
                tab["items"].append(full)
                existing.add(full)
        write_json(tab_path, tab)

        print(f"Added {len(new_blocks)} blocks, {len(new_items)} items, {recipe_count} MIT recipes. Creative tab now has {len(tab['items'])} entries.")

if __name__ == "__main__":
    main()
