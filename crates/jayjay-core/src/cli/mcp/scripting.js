function run([command, target, json]) {
  const args = JSON.parse(json);
  const app = Application(target);
  const closed = JSON.stringify({ open: false });
  const state = (repo) =>
    JSON.stringify(
      {
        open: true,
        path: repo.path(),
        revset: repo.revset(),
        selected_change_ids: repo.selectedChangeIds(),
        error_message: repo.errorMessage(),
        notice: repo.notice(),
      },
      (key, value) => value ?? undefined,
      2,
    );

  switch (command) {
    case "navigate": {
      let repo;
      if (args.repo != null) {
        repo = app.openRepository(args.repo);
      } else {
        repo = app.frontRepository();
        if (!repo) throw new Error("No JayJay repository window is open");
      }
      if (args.revset != null) repo.revset = args.revset;
      if (args.change != null) app.selectChange(args.change, { in: repo });
      if (args.file != null) app.showFile(args.file, { in: repo });
      return state(repo);
    }
    case "overview": {
      const options = { matching: args.filter };
      if (args.change != null) options.selecting = args.change;
      const lane = app.showOverview(args.repo, options);
      return JSON.stringify({ filter: args.filter, selected_lane_id: lane ?? undefined }, null, 2);
    }
    case "selection": {
      if (!app.running()) return closed;
      const repo = args.repo != null ? app.repositories.byId(args.repo) : app.frontRepository();
      return repo && repo.exists() ? state(repo) : closed;
    }
  }
}
