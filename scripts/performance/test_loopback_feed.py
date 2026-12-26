import http.client
import io
import json
import threading
import unittest
from unittest.mock import Mock

from generate_feed_fixture import encode_fixture
from loopback_feed import BATCH, NODE, SOURCES, FeedHandler, FeedServer, Snapshot


class LoopbackFeedTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.snapshot = Snapshot(encode_fixture(3000))
        cls.log = io.StringIO()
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
            connection.request(method, path, body=None if body is None else json.dumps(body),
                               headers={"Content-Type": "application/json", **(headers or {})})
            response = connection.getresponse()
            return response.status, dict(response.getheaders()), json.loads(response.read())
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


if __name__ == "__main__":
    unittest.main()
