function run([command, target, ...args]) {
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
  const repository = (path) => {
    if (path) return app.openRepository(path);
    const front = app.frontRepository();
    if (!front) throw new Error("No JayJay repository window is open");
    return front;
  };

  switch (command) {
    case "open": {
      const [path, revset, change, file] = args;
      const repo = app.openRepository(path);
      if (revset) repo.revset = revset;
      if (change) app.selectChange(change, { in: repo });
      if (file) app.showFile(file, { in: repo });
      return state(repo);
    }
    case "select": {
      const [change, path, revset] = args;
      const repo = repository(path);
      if (revset) repo.revset = revset;
      app.selectChange(change, { in: repo });
      return state(repo);
    }
    case "show": {
      const [file, path] = args;
      const repo = repository(path);
      app.showFile(file, { in: repo });
      return state(repo);
    }
    case "overview": {
      const [path, filter, change] = args;
      const options = { matching: filter };
      if (change) options.selecting = change;
      const lane = app.showOverview(path, options);
      return JSON.stringify({ filter, selected_lane_id: lane ?? undefined }, null, 2);
    }
    case "selection": {
      if (!app.running()) return closed;
      const [path] = args;
      const repo = path ? app.repositories.byId(path) : app.frontRepository();
      return repo && repo.exists() ? state(repo) : closed;
    }
  }
}
