"""Picks the bundled exercises from the Lichess puzzle database (CC0): python make-puzzles.py rows.json ../core/data/puzzles.json"""
import json, random, sys
rows = json.load(open(sys.argv[1], encoding='utf8'))
wanted = ['mateIn1', 'mateIn2', 'mateIn3', 'hangingPiece', 'fork', 'pin', 'skewer', 'discoveredAttack', 'deflection', 'trappedPiece', 'backRankMate', 'promotion', 'defensiveMove', 'attraction', 'endgame']
random.seed(1); random.shuffle(rows)
count, chosen = {}, []
for r in rows:
    if not isinstance(r, dict): r = dict(zip(['PuzzleId', 'FEN', 'Moves', 'Rating', 'RatingDeviation', 'Popularity', 'NbPlays', 'Themes'], r))
    rating, themes = int(r['Rating']), r['Themes'] if isinstance(r['Themes'], list) else r['Themes'].split()
    if not 400 <= rating < 2200 or int(r['Popularity']) < 88 or int(r['NbPlays']) < 400 or int(r['RatingDeviation']) > 90: continue
    moves = r['Moves'] if isinstance(r['Moves'], list) else r['Moves'].split()
    if len(moves) > 8: continue
    theme = next((t for t in wanted if t in themes), None)
    if not theme: continue
    key = (theme, rating // 200)
    if count.get(key, 0) >= 60: continue
    count[key] = count.get(key, 0) + 1
    chosen.append([r['PuzzleId'], r['FEN'], ' '.join(moves), rating, theme])
chosen.sort(key=lambda x: x[3])
json.dump(chosen, open(sys.argv[2], 'w', encoding='utf8'), separators=(',', ':'))
print(len(chosen), 'puzzles'); [print(t, [count.get((t, b), 0) for b in range(2, 11)]) for t in wanted]
