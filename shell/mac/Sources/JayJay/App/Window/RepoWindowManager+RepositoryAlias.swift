extension RepoWindowManager {
    func updateRepositoryAlias(_ alias: String?, primaryRoot: String) {
        for model in registeredRepos.values.compactMap(\.viewModel) where model.primaryRoot == primaryRoot {
            model.repositoryAlias = alias
        }
    }
}
