# Large projects

Measured on linux-x64 (Ryzen 9 8945HX) with Node 22.24.0.

The first launch takes longer with a larger dependency tree. Later launches do not, because the launcher reads one small file and then starts Node.

| `node_modules` | files | bundle time | first launch | later launches |
|---|---|---|---|---|
| none | 0 | 3.3 s | 123 ms | 16.8 ms |
| 14 MB | 5,500 | 3.0 s | 141 ms | 16.6 ms |
| 100 MB (real npm tree) | 14,926 | 3.5 s | 220 ms | 54.2 ms |
| 142 MB | 27,500 | 3.8 s | 211 ms | 16.5 ms |
| 755 MB | 110,000 | 7.5 s | 637 ms | 17.1 ms |

In the 100 MB row, the app loads express, lodash and dayjs, and Node needs the extra time to resolve them. The other rows are generated trees that the app does not load, and they compress better than real ones.
