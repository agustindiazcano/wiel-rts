"""Talks to the game through `wiel_studio mcp`, as an agent does: patch, refusal, picture, trial and undo.

    python sandbox/agent_link_check.py target/iter

It opens a game without a window on a map of its own and closes it at the end. About half a minute.
"""
import base64, json, os, pathlib, subprocess, sys, tempfile, time

root = pathlib.Path(__file__).resolve().parent.parent
bins = (root / sys.argv[1]).resolve()
exe = ".exe" if os.name == "nt" else ""
out = root / "sandbox" / "out"
out.mkdir(parents=True, exist_ok=True)

with tempfile.TemporaryDirectory() as tmp:
    env = dict(os.environ, WIEL_LINK_DIR=tmp)
    script = pathlib.Path(tmp, "open.txt")
    script.write_text("gfx toaster\nmake new 1 small flat grass 1\nagent link\nwait 150\n")
    log = open(pathlib.Path(tmp, "game.log"), "w")
    game = subprocess.Popen([bins / f"wiel_rts{exe}", "--headless", "--script", script, "--exit-after-script", "--maps", pathlib.Path(tmp, "maps")], env=env, cwd=root, stdout=log, stderr=log)
    mcp = subprocess.Popen([bins / f"wiel_studio{exe}", "mcp"], env=env, cwd=root, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8")
    n = 0

    def rpc(method, params):
        global n
        n += 1
        mcp.stdin.write(json.dumps({"jsonrpc": "2.0", "id": n, "method": method, "params": params}) + "\n")
        mcp.stdin.flush()
        return json.loads(mcp.stdout.readline())["result"]

    def tool(name, /, **args):
        t = time.time()
        r = rpc("tools/call", {"name": name, "arguments": args})
        text = next(c["text"] for c in r["content"] if c["type"] == "text")
        print(f"{name}: {(time.time() - t) * 1000:.0f} ms  {text[:150]!r}")
        return not r.get("isError", False), text, r["content"]

    try:
        assert "map_apply_patch" in [t["name"] for t in rpc("tools/list", {})["tools"]]
        ok, text, _ = tool("map_get")
        assert not ok and "not open" in text, "without a game it has to say so"
        limit = time.time() + 120
        while not pathlib.Path(tmp, "agent_link.json").exists():
            assert time.time() < limit and game.poll() is None, "the game did not open the link"
            time.sleep(0.2)
        ok, text, _ = tool("map_get")
        assert ok and json.loads(text)["editor_open"]
        assert "bag_wall" in tool("map_list_assets")[1]
        assert tool("map_get_selection")[0]
        ok, text, _ = tool("map_apply_patch", **json.loads((root / "sandbox/agent/broken.json").read_text()))
        assert not ok and "crate" in text
        camp = json.loads((root / "sandbox/agent/camp.json").read_text())
        assert tool("map_validate_patch", **camp)[0]
        ok, text, _ = tool("map_apply_patch", **camp)
        assert ok and json.loads(text)["added"] == 21
        plank = json.loads((root / "sandbox/agent/plank.json").read_text())
        ok, text, _ = tool("map_make_model", name="plank", label="plank", sculpt=plank)
        assert ok and json.loads(text)["prefab"] == "made_plank", text
        ok, text, _ = tool("map_apply_patch", upsert=[{"id": "plank", "type": "prop", "prefab": "made_plank", "pos": [0, 0, 14]}])
        assert ok, text
        assert not tool("map_make_model", name="../plank", sculpt=plank)[0]
        assert not tool("map_make_model", name="bad", sculpt={"parts": []})[0]
        assert tool("map_show", center=[0, 0], across=30, say="a camp")[0]
        for view in ("top", "angle"):
            ok, _, content = tool("map_capture", view=view, center=[0, 0], across=100)
            assert ok and content[0]["type"] == "image"
            (out / f"agent_link_{view}.jpg").write_bytes(base64.b64decode(content[0]["data"]))
        assert tool("map_play_test", action="start")[0]
        assert not tool("map_apply_patch", **camp)[0], "nothing changes while the map is played"
        assert tool("map_play_test", action="finish")[0]
        assert len(json.loads(tool("map_get")[1])["your_layer"]) == 22, "the camp and the plank"
        assert tool("map_undo_patch")[0] and tool("map_undo_patch")[0]
        assert not json.loads(tool("map_get")[1])["your_layer"]
        print("the link works")
    finally:
        mcp.kill()
        game.kill()
        game.wait()
        log.close()
