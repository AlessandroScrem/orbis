```mermaid
flowchart TD
    A[Remove Asset] --> B[DependencyGraph]
    M[Mesh] -->|depends on| MAT[Material]
    MAT -->|depends on| T[Texture]

    B --> C[Remove dependency edges]
    C --> D{Dependent resources still used?}
    D -->|Yes| E[Keep resource]
    D -->|No| F[Remove from AssetRegistry]
    F --> G[Release GPU resource]
```