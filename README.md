# Git view

**Voir l'historique Git d'un agent sans quitter Squadron.**

![Git view dans Squadron](docs/screenshot.png)

Git view ajoute un bouton **Git** dans les outils de chaque agent. Il ouvre, à côté de la conversation, l'historique du dossier où l'agent travaille :

- le graphe de toutes les branches, avec les tags et l'avance ou le retard de chaque branche sur `main` ;
- les fichiers modifiés par chaque commit, avec leur diff ;
- les modifications pas encore commitées ;
- le changement de branche, par un double-clic.

Le panneau se met à jour tout seul quand l'agent a fini : ses nouveaux commits apparaissent sans rien faire.

## Installer

Dans Squadron : **Settings › Extensions › All extensions › From a repository**, puis `akki-team/squadron-git-view`.

---

# Git view (English)

**See an agent's Git history without leaving Squadron.**

Git view adds a **Git** button to each agent's tools. It opens the history of the agent's folder beside the conversation: the branch graph, the files and diff of each commit, the uncommitted changes, and branch switching with a double-click. It refreshes when the agent finishes its turn.

**Install:** in Squadron, **Settings › Extensions › All extensions › From a repository**, then `akki-team/squadron-git-view`.

Runs `git` in the agent's folder only, no network access. Squadron 0.66.0 or later. MIT license.
