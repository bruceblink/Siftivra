import http.client
import io
import json
import threading
import unittest
from unittest.mock import Mock

from generate_feed_fixture import encode_fixture
from loopback_feed import BATCH, NODE, SOURCES, FeedHandler, FeedServer, Snapshot
from native_samples_evidence import loopback_events


class EvidenceLog(io.StringIO):
    """Reading Content-Length bytes does not imply the server flushed its log."""

    def __init__(self):
        super().__init__()
        self.flushed = threading.Event()

    def flush(self):
        super().flush()
        self.flushed.set()


class LoopbackFeedTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.snapshot = Snapshot(encode_fixture(3000))
        cls.log = EvidenceLog()
        cls.server = FeedServer(0, cls.snapshot, cls.log)
        cls.thread = threading.Thread(target=cls.server.serve_forever)
        cls.thread.start()

    @classmethod
    def tearDownClass(cls):
        cls.server.shutdown()
        cls.thread.join()
        cls.server.server_close()

    def request(self, method, path, body=None, headers=None):
        connection = http.client.HTTPConnection("127.0.0.1", self.server.server_port, timeout=5)
        try:
            self.log.flushed.clear()
            connection.request(method, path, body=None if body is None else json.dumps(body),
                               headers={"Content-Type": "application/json", **(headers or {})})
            response = connection.getresponse()
            payload = json.loads(response.read())
            self.assertTrue(self.log.flushed.wait(5), "server did not flush request evidence")
            return response.status, dict(response.getheaders()), payload
        finally:
            connection.close()

    def test_node_catalog_and_complete_batch(self):
        self.assertEqual(self.server.server_address[0], "127.0.0.1")
        status, _, node = self.request("GET", NODE)
        self.assertEqual(status, 200)
        self.assertEqual(node["data"]["endpoints"]["sourceBatch"], BATCH)
        status, _, catalog = self.request("GET", SOURCES)
        self.assertEqual(status, 200)
        self.assertEqual(catalog["meta"]["sourceCount"], 30)
        ids = [source["id"] for source in catalog["data"]["sources"]]
        status, _, batch = self.request("POST", BATCH, {"sources": ids, "limit": 20})
        self.assertEqual(status, 200)
        self.assertEqual(batch["meta"]["filters"]["sourceIds"], ids)
        self.assertEqual(batch["meta"]["itemCount"], 120)
        self.assertEqual(batch["meta"]["unfilteredItemCount"], 120)
        self.assertTrue(all(len(source["items"]) == 4 for source in batch["data"]))
        self.assertEqual(len({item["url"] for source in batch["data"] for item in source["items"]}), 120)
        self.assertEqual(batch["data"][0]["items"][0]["title"], "Synthetic article 000001")

    def test_single_and_since_echo(self):
        status, headers, response = self.request("GET", f"{SOURCES}/source-01/items?limit=2",
                                                 headers={"Origin": "http://localhost:3000"})
        self.assertEqual(status, 200)
        self.assertEqual(headers["Access-Control-Allow-Origin"], "http://localhost:3000")
        self.assertEqual(len(response["data"]["items"]), 2)
        self.assertEqual(response["meta"]["unfilteredItemCount"], 4)
        since = self.snapshot.generated_at + 1
        status, _, response = self.request("POST", BATCH, {"sources": ["source-01"], "since": since})
        self.assertEqual(status, 200)
        self.assertEqual(response["meta"]["filters"]["since"], since)
        self.assertEqual(response["data"][0]["status"], "empty")

    def test_rejects_unknown_sources_routes_and_origins(self):
        self.assertEqual(self.request("POST", BATCH, {"sources": ["missing"]})[0], 400)
        self.assertEqual(self.request("POST", BATCH, {"sources": ["source-01"] * 2})[0], 400)
        self.assertEqual(self.request("GET", "/api/v1/refresh")[0], 404)
        self.assertEqual(self.request("GET", NODE, headers={"Origin": "https://example.com"})[0], 403)
        self.assertEqual(self.request("GET", NODE, headers={"Host": "example.com"})[0], 403)

    def test_evidence_contains_counts_without_payload(self):
        self.request("GET", NODE)
        events = [json.loads(line) for line in self.log.getvalue().splitlines()]
        self.assertEqual(events[-1]["route"], NODE)
        self.assertEqual(events[-1]["status"], 200)
        self.assertNotIn("client", events[-1])
        self.assertIs(events[-1]["body_complete"], True)
        self.assertGreater(events[-1]["response_bytes"], 0)
        self.assertNotIn("Synthetic article", self.log.getvalue())

    def test_interrupted_body_does_not_report_intended_length(self):
        for failure in ("headers", "body", "short-write"):
            with self.subTest(failure=failure):
                handler = FeedHandler.__new__(FeedHandler)
                handler.server, handler.command, handler.headers = self.server, "GET", {}
                handler.send_response = Mock()
                handler.send_header = Mock()
                handler.end_headers = Mock(side_effect=BrokenPipeError if failure == "headers" else None)
                handler.wfile = Mock()
                if failure == "body":
                    handler.wfile.write.side_effect = ConnectionResetError
                elif failure == "short-write":
                    handler.wfile.write.return_value = 1
                handler.send_result(200, NODE, {"data": {}})
                event = json.loads(self.log.getvalue().splitlines()[-1])
                self.assertIs(event["body_complete"], False)
                self.assertIsNone(event["response_bytes"])


class PairedLoopbackFeedTests(unittest.TestCase):
    def test_paired_clients_receive_identical_articles_and_order(self):
        for rows in (3000, 10000):
            with self.subTest(rows=rows):
                log = EvidenceLog()
                with FeedServer(0, Snapshot(encode_fixture(rows)), log, paired=True) as server:
                    thread = threading.Thread(target=server.serve_forever)
                    thread.start()
                    try:
                        def request(client, method, path, body=None, origin=None):
                            connection = http.client.HTTPConnection("127.0.0.1", server.server_port, timeout=5)
                            headers = {"Host": f"{client}:{server.server_port}", "Content-Type": "application/json"}
                            if origin:
                                headers["Origin"] = origin
                            try:
                                log.flushed.clear()
                                connection.request(method, path, body=None if body is None else json.dumps(body), headers=headers)
                                response = connection.getresponse()
                                payload = json.loads(response.read())
                                self.assertTrue(log.flushed.wait(5), "server did not flush request evidence")
                                return response.status, dict(response.getheaders()), payload
                            finally:
                                connection.close()

                        native = request("127.0.0.1", "GET", SOURCES)[2]["data"]["sources"]
                        status, headers, reference = request("localhost", "GET", SOURCES, origin="null")
                        self.assertEqual(status, 200)
                        self.assertEqual(headers["Access-Control-Allow-Origin"], "null")
                        reference = reference["data"]["sources"]
                        ids = [source["id"] for source in native]
                        aliases = ["ext.siftivra-s3." + source_id for source_id in ids]
                        self.assertEqual([source["id"] for source in reference], aliases)
                        for original, alias in zip(native, reference):
                            self.assertEqual(alias, {**original, "id": "ext.siftivra-s3." + original["id"],
                                                     "interval": 120000, "color": "primary"})
                        native_batch = request("127.0.0.1", "POST", BATCH, {"sources": ids, "limit": 20})[2]
                        status, _, ref_batch = request("localhost", "POST", BATCH, {"sources": aliases, "limit": 20})
                        self.assertEqual(status, 200)
                        self.assertEqual(ref_batch["meta"]["filters"]["sourceIds"], aliases)
                        self.assertEqual(ref_batch["meta"]["itemCount"], 120)
                        for source, alias in zip(native_batch["data"], ref_batch["data"]):
                            self.assertEqual(alias, {**source, "id": "ext.siftivra-s3." + source["id"]})
                            self.assertEqual(len(source["items"]), 4)
                        for host, ordered_ids in (("127.0.0.1", ids[::-1]), ("localhost", aliases[::-1])):
                            status, _, response = request(host, "POST", BATCH, {"sources": ordered_ids, "limit": 2})
                            self.assertEqual(status, 200)
                            self.assertEqual(response["meta"]["filters"]["sourceIds"], ordered_ids)
                            self.assertEqual([source["id"] for source in response["data"]], ordered_ids)
                            self.assertTrue(all(len(source["items"]) == 2 for source in response["data"]))
                        for host, invalid in (("localhost", ids), ("127.0.0.1", aliases),
                                              ("localhost", [aliases[0], ids[1]]),
                                              ("localhost", [aliases[0], aliases[0]]),
                                              ("localhost", ["ext.siftivra-s3.source-1"]),
                                              ("localhost", ["ext.siftivra-s3.source-31"])):
                            self.assertEqual(request(host, "POST", BATCH, {"sources": invalid})[0], 400)
                        for host, source_id in (("127.0.0.1", ids[0]), ("localhost", aliases[0])):
                            for invalid in ({"limit": None}, {"limit": True}, {"since": -1}, {"since": None},
                                            {"latest": None}, {"extra": "unexpected"}):
                                self.assertEqual(request(host, "POST", BATCH, {"sources": [source_id], **invalid})[0], 400)
                        self.assertEqual(request("localhost", "GET", f"{SOURCES}/source-01/items")[0], 404)
                        events = [json.loads(line) for line in log.getvalue().splitlines()]
                        for event in events:
                            if event["client"] in ("siftivra", "latestnews"):
                                bounds = {"first_sequence": event["sequence"], "last_sequence": event["sequence"]}
                                self.assertEqual(loopback_events(bounds, log.getvalue().encode()), [event])
                        self.assertEqual([event["client"] for event in events[:4]],
                                         ["siftivra", "latestnews", "siftivra", "latestnews"])
                        self.assertEqual([event["sequence"] for event in events], list(range(1, len(events) + 1)))
                        self.assertNotIn("Synthetic article", log.getvalue())
                        self.assertNotIn("ext.siftivra-s3.source", log.getvalue())
                    finally:
                        server.shutdown()
                        thread.join()


if __name__ == "__main__":
    unittest.main()
