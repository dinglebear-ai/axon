const test = require("node:test");
const assert = require("node:assert/strict");

const { buildContext, loadFiles } = require("./helpers/load-extension.js");

test("search and research show indexing info only when indexing was requested", () => {
  const context = buildContext();
  loadFiles(context, [
    "src/sidepanel/launcher-data.js",
    "src/sidepanel/launcher-prep.js"
  ]);

  for (const kind of ["search", "research"]) {
    const plain = context.AxonPrep[kind]({
      source_index_status: "not_queued", source_jobs: [], source_jobs_rejected: []
    });
    assert.equal(plain.source_index_status, null, kind);

    const indexed = context.AxonPrep[kind]({
      source_index_status: "queued", source_jobs: [{ job_id: "j" }], source_jobs_rejected: []
    });
    assert.equal(indexed.source_index_status.enqueued, 1, kind);
  }
});
