"""Exercise the packaged Windows engine with a temporary archive."""
import json
import os
from pathlib import Path
from queue import Queue
import subprocess
from tempfile import TemporaryDirectory
from threading import Thread

runtime = Path(__file__).resolve().parents[2] / "wallet-runtime"
with TemporaryDirectory(prefix="xa-native-integration-") as folder:
    archive = Path(folder) / "saved"
    process = subprocess.Popen([runtime / "node.exe", "--no-warnings", runtime / "worker.mjs", archive],
                               cwd=runtime, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                               text=True, encoding="utf8", env=os.environ | {"XA_GPU_PYTHON": str(runtime / "python/python.exe")})
    events = Queue()
    def reader():
        for line in process.stdout:
            events.put(json.loads(line))
    Thread(target=reader, daemon=True).start()
    def send(kind, **args):
        process.stdin.write(json.dumps({"type": kind, **args}) + "\n")
        process.stdin.flush()
    def wait(kind):
        while True:
            event = events.get(timeout=120)
            if event["type"] == "done" and event.get("error") or event["type"] == "notice" and kind != "notice":
                raise RuntimeError(event["message"])
            if event["type"] == kind:
                return event
    try:
        catalog = wait("catalog")
        assert catalog["devices"], "Integration test requires a supported GPU"
        targets = ["0x0000000000000000000000000000000000001234",
                   "0x0000000000000000000000000000000000005678",
                   "0x000000000000000000000000000000000000abcd"]
        target = targets[0]
        for processor in ("cpu", "0"):
            settings = dict(mode="exact", chain="eth", generation="private-key", processor=processor,
                            workers=1, custom="", packs=[], overflow_limit=1000)
            send("begin", id=1, settings=settings, key=processor, preload=True)
            wait("load")
            send("words", id=1, words=targets[:2])
            send("words", id=1, words=[targets[2], target, target[:-1], target + "0", target[:-1] + "g"])
            send("end", id=1)
            loaded = wait("loaded")
            assert (loaded["eligible"], loaded["skipped"]) == (3, 3), loaded
        print("Passed multi-target Ethereum address list validation on CPU and GPU.", flush=True)
        cases = [("eth", "recovery-phrase", "cpu"), ("sol", "private-key", "cpu"),
                 ("btc", "recovery-phrase", "0"), ("sol", "recovery-phrase", "0"), ("eth", "private-key", "0"),
                 ("btc", "private-key", "hybrid")]
        for index, (chain, mode, processor) in enumerate(cases):
            settings = dict(mode="any", chain=chain, generation=mode, processor=processor, workers=1, target=1,
                            scope="any", direct="", custom="", packs=[], styles=[], overflow_limit=1000)
            send("begin", id=index, settings=settings, key="")
            wait("load")
            send("end", id=index)
            wait("started")
            wait("done")
            send("list", filters={"chain": chain, "sort": "new", "pageSize": 1})
            summary = wait("list")["wallets"][0]
            send("reveal", id=summary["id"])
            wallet = wait("reveal")["wallet"]
            assert wallet["privateKey"] and wallet["address"] == summary["address"]
            if mode == "recovery-phrase":
                assert len(wallet["phrase"].split()) == 12
            print("Passed", chain, mode, processor, flush=True)
        filters = dict(sort="new", category="all", position="all", minRank=0, minRepeat=3,
                       showWords=True, showRepeated=True, page=0, pageSize=2, query="")
        send("session", group="search", filters=filters)
        page = wait("session")
        assert page["filtered"] == len(cases) and len(page["wallets"]) == 2
        assert all("privateKey" not in row and "phrase" not in row for row in page["wallets"])
        send("session", group="search", filters=filters | {"page": 1})
        assert not {w["id"] for w in page["wallets"]}.intersection(w["id"] for w in wait("session")["wallets"])
        send("session", group="rare", filters=filters)
        assert wait("session")["total"] == 0
        send("exportSession", group="both", importBatch=False)
        assert "Exported 6 wallets" in wait("notice")["message"]
        send("clearSession", group="both", filters=filters)
        assert wait("session")["primary"] == 0
        send("list", filters={})
        assert wait("list")["total"] == len(cases)
        send("preview", settings=dict(mode="filtered", chain="sol", scope="any", custom="", direct="moon",
                                      library=False, packs=[], fit=False, leet=False, min_length=3, prefix="", suffix="", styles=[]))
        assert wait("preview")["odds"]["probability"] > 0
        print("Passed live collection paging, summary privacy, session export, clearing and hunt preview.")
        send("export", selection={"filters": {}})
        wait("notice")
        send("import", path=str(next((archive / "exports").glob("*.json"))))
        wait("refresh")
        send("batches")
        batch = wait("batches")["rows"][0]
        assert batch["wallets"] == len(cases)
        send("delete", id=batch["id"], batch=True)
        wait("refresh")
        send("list", filters={})
        assert wait("list")["total"] == len(cases)
        send("totals")
        assert int(wait("totals")["runs"]) == len(cases)
        print("Passed export, reimport, batch deletion, saved collection and run totals.")
    finally:
        send("quit")
        process.stdin.close()
        process.wait(timeout=25)
