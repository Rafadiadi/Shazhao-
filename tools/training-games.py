"""Human games for `tune` from a (partly downloaded) Lichess month file: python training-games.py month.pgn.zst games.txt  (Python 3.14)"""
import re, sys
from compression import zstd
source, out = open(sys.argv[1], 'rb'), open(sys.argv[2], 'w', newline='\n')
decoder, buffer, seen, kept = zstd.ZstdDecompressor(), b'', 0, 0
head = lambda g, name: (re.search(rb'\[' + name + rb' "([^"]*)"\]', g) or [b'', b''])[1]
while chunk := source.read(1 << 20):
    while chunk:
        buffer += decoder.decompress(chunk); chunk = b''
        if decoder.eof: chunk, decoder = decoder.unused_data, zstd.ZstdDecompressor()
    games = buffer.split(b'\n\n[Event '); buffer = games.pop()
    for g in games:
        seen += 1
        clock, elo = head(g, b'TimeControl').split(b'+'), (head(g, b'WhiteElo'), head(g, b'BlackElo'))
        if len(clock) != 2 or int(clock[0]) + 40 * int(clock[1]) < 180 or b'BOT' in g[:900] or head(g, b'Termination') != b'Normal': continue
        if not all(x.isdigit() and int(x) >= 1700 for x in elo) or abs(int(elo[0]) - int(elo[1])) > 250: continue
        body = re.sub(rb'\{[^}]*\}|\d+\.+|\$\d+|[!?]', b' ', g.rsplit(b'\n\n', 1)[-1]).split()
        if len(body) < 30: continue
        out.write((body[-1] + b' ' + b' '.join(body[:-1])).decode() + '\n'); kept += 1
print(seen, 'read,', kept, 'kept')
