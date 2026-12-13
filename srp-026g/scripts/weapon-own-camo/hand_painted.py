"""Which appearances are added after the donor port. Also filter its input TSV."""
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent


def hand_painted(body):
    family = body.partition('_')[0]
    return (body == 'ash_12_ariadne' or (HERE / body).is_dir()
            or (HERE / family / 'collection.py').is_file())


if __name__ == '__main__':
    for line in (HERE / 'camouflages.tsv').read_text().splitlines():
        if line.startswith('#') or not hand_painted(line.split('\t')[3]):
            print(line)
