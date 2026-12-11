#!/usr/bin/env python3
"""Draw the tiles of classics/ and artists/ (768 x 768 WebP) from free swatches and textures.

python3 classics_art.py fetch DIR                 download the sources below into DIR
python3 classics_art.py build --sources DIR [--out DIR] [--artists DIR]

classics/: real camouflage patterns. Each row crops a square of a swatch (SWATCHES: the file, its
licence and the exact bytes used, by sha256), evening out a photograph's lighting where asked, and
makes it periodic with a minimum-cost seam on the wrapped edges; a swatch that is itself a seamless
tile is used whole (a row with no crop). The swatches are free ones, mostly from Wikimedia Commons,
and the pictures Ivan sent on the Skhid Discord (IVAN), whose lossless copies are in ivan/.
artists/: camouflage textures drawn by artists (ARTIST_ROWS), seamless tiles used whole or cropped
the same way. classics/SOURCES.txt and artists/SOURCES.txt say where each one comes from.
A source may be a member of an archive ('name::member'): a ZIP, or a 7z read with the 7z tool.
Three swatches replace older tiles of initial/ and are written there (INITIAL), keeping their items;
MM-25's is stitched from crops of its picture at the picture's own scale (quilt()).
Pillow, NumPy and SciPy (and 7z for one archive); with NumPy 2.4.4, Pillow 13.0.0 and SciPy 1.17.1
it reproduces classics/*.webp, artists/*.webp and initial/mm-14, mm-25 and dune-chip.webp byte for byte. Each row's id
is its item in the game dictionary.
"""
import argparse
import csv
import hashlib
import io
import subprocess
import time
import zipfile
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

HERE = Path(__file__).resolve().parent
SIZE = 768
COMMONS = 'https://commons.wikimedia.org/wiki/File:'
# Pictures a player, Ivan ("Ivan The Flamethrower"), posted on the Skhid Discord on 2026-12-07 with the
# real names of our patterns, used with the owner's permission; their licence is not stated. Discord's
# links expire, so lossless copies are kept in ivan/ (classics/SOURCES.txt: each one's original file).
IVAN = 'https://discord.com/channels/1340318171525025904/1579450546035888158/'
IVAN_TERMS = "no licence stated, used with the owner's permission"

# name: (Commons file or page, download (the original, a standard thumbnail or a file of this folder),
# its sha256, licence, author)
SWATCHES = {
    'lizard': ('French_Lizard_Pattern_Swatch_from_the_1950s.png',
               'https://thumb.wikimedia.org/wikipedia/commons/thumb/c/c0/French_Lizard_Pattern_Swatch_from_the_1950s.png/3840px-French_Lizard_Pattern_Swatch_from_the_1950s.png',
               '509994ed27ced6b3a775cc415f0ee8c298809698f1e444cbd7b57c81eafba31d', 'CC0', 'VoltigeurFR'),
    'cce': ('Bariolage_Centre-Europe.png',
            'https://upload.wikimedia.org/wikipedia/commons/1/1a/Bariolage_Centre-Europe.png',
            '793ca83c12eec6ac8308fd077a446fe9fd4f118d14eef779ea40074d89c04902', 'CC0', 'Youri BRIAND'),
    'nfpblue': ('M19_NFP_Blue_-_Dutch_pattern.jpg',
                'https://upload.wikimedia.org/wikipedia/commons/9/9a/M19_NFP_Blue_-_Dutch_pattern.jpg',
                '67d2731157410be98125e41fe9161fc16f78008131bbe1e013f62c6fff74e3c8', 'CC BY-SA 4.0',
                'Ministerie van Defensie (Netherlands)'),
    # The right-hand disc of the Ministry's explanation graphic of 4 Aug 2025 (initial/mm-25.webp).
    'mm25': ('https://mod.gov.ua/en/news/mo-d-clarifies-in-response-to-service-members-requests-trial-batches-of-clothing-and-gear-featuring-a-new-camouflage-pattern-will-be-procured',
             'https://mod.gov.ua/assets/34-p-camo-04aug-ws01-eng-704d2c5d84.webp',
             '237f648dc5ccad8c79f8e1e25d8eaaef30d6d1d7967fedf767ac1446b94f2275',
             'Ukrainian Ministry of Defence, 4 Aug 2025', 'Ministry of Defence of Ukraine'),
    'puma': ('Kamuflaż_wz._89.png',
            'https://thumb.wikimedia.org/wikipedia/commons/thumb/3/30/Kamufla%C5%BC_wz._89.png/1920px-Kamufla%C5%BC_wz._89.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
            'e6b05afe0a19306a2035ae81c9e71cce147e4ce7509a9efd42c537c98e4fa1c3', 'CC BY-SA 4.0', 'Magnum045'),
    'moro': ('Moro.wzor.tkaniny.svg',
            'https://thumb.wikimedia.org/wikipedia/commons/thumb/4/4a/Moro.wzor.tkaniny.svg/1920px-Moro.wzor.tkaniny.svg.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
            '0122a287ec6892f401cbb07a37dc042503a65fca22d759bd517a0b4391ebbded', 'public domain (released by the author)', 'Julo'),
    'taz-83-ii': ('Alpenflage_(cropped).JPG',
                 'https://thumb.wikimedia.org/wikipedia/commons/thumb/6/64/Alpenflage_%28cropped%29.JPG/1280px-Alpenflage_%28cropped%29.JPG?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                 '69f77cec64e10ab054dbe9649fd6b1c645a4a247f106019424cdbb9a8c0383e8', 'CC BY-SA 3.0', 'Bouterolle'),
    'tropentarn-ii': ('Tropentarn.png',
                     'https://thumb.wikimedia.org/wikipedia/commons/thumb/6/63/Tropentarn.png/1280px-Tropentarn.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                     '78c98aaef6cc84fcd73f898bdf03f2e4b30514928499aefbe50f4144b37a0748', 'CC BY-SA 4.0', 'Skjoldbro'),
    'rust-flecktarn': ('Chinese_Flecktarn.png',
                      'https://thumb.wikimedia.org/wikipedia/commons/thumb/f/fb/Chinese_Flecktarn.png/1280px-Chinese_Flecktarn.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                      'd82646e73c3e587b64db854bc96048cf8459b91b626588c747fab2f4b10e320d', 'CC BY-SA 4.0', 'Skjoldbro'),
    'savanna-flecktarn': ('Indian_Flecktarn.png',
                         'https://thumb.wikimedia.org/wikipedia/commons/thumb/4/4e/Indian_Flecktarn.png/1280px-Indian_Flecktarn.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                         '8477b3ee0d9270cffb2106a7b148b6984c6da1b17d1e141b7c72e188ea5bf3f6', 'CC BY-SA 4.0', 'Skjoldbro'),
    't-99-winter': ('T99_DK_camo.jpg',
                   'https://thumb.wikimedia.org/wikipedia/commons/thumb/1/12/T99_DK_camo.jpg/1280px-T99_DK_camo.jpg?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                   'edcf2529c1a993864b35b0f67bb20216e3151f604c7dc8c051ab7a41f231a491', 'CC BY-SA 4.0', 'Skjoldbro'),
    'nfp-green': ('M19_NFP_Green_-_Dutch_pattern.jpg',
                 'https://thumb.wikimedia.org/wikipedia/commons/thumb/7/7a/M19_NFP_Green_-_Dutch_pattern.jpg/960px-M19_NFP_Green_-_Dutch_pattern.jpg?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                 '6426d499e832672fa21199196f6be8a177675eda6995dfdb3a733631ced8c296', 'CC BY-SA 4.0', 'Ministerie van Defensie (Netherlands)'),
    'nfp-multitone': ('M19_NFP_Multitone_-_Dutch_pattern.jpg',
                     'https://thumb.wikimedia.org/wikipedia/commons/thumb/7/76/M19_NFP_Multitone_-_Dutch_pattern.jpg/960px-M19_NFP_Multitone_-_Dutch_pattern.jpg?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                     'ad3df6b190c98eb68216884f213850a863ca81d94971202bd4bb91110c930107', 'CC BY-SA 4.0', 'Ministerie van Defensie (Netherlands)'),
    'nfp-cloth': ('Netherlands_Fractal_Pattern.jpg',
                 'https://thumb.wikimedia.org/wikipedia/commons/thumb/2/2c/Netherlands_Fractal_Pattern.jpg/1920px-Netherlands_Fractal_Pattern.jpg?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                 'c832a9e3c79a65c5e91b933a4a866e503856b57385b2871e19c2f1549c0a3de0', 'CC BY-SA 4.0', 'Ministerie van Defensie (Netherlands)'),
    'daguet': ('Bariolage_Daguet_(Couleurs_CIELAB_officielles).png',
              'https://thumb.wikimedia.org/wikipedia/commons/thumb/2/20/Bariolage_Daguet_%28Couleurs_CIELAB_officielles%29.png/960px-Bariolage_Daguet_%28Couleurs_CIELAB_officielles%29.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
              '389abf6b2e6cd68ea468e5a0e5f7ad904d23adbe3192eb8dce52ac9344857178', 'CC0', 'Youri BRIAND'),
    'snow-terrain': ('Bariolage_zone_enneigée_(version_enneigée_du_Bariolage_multi-environnement).png',
                    'https://thumb.wikimedia.org/wikipedia/commons/thumb/7/7a/Bariolage_zone_enneig%C3%A9e_%28version_enneig%C3%A9e_du_Bariolage_multi-environnement%29.png/1920px-Bariolage_zone_enneig%C3%A9e_%28version_enneig%C3%A9e_du_Bariolage_multi-environnement%29.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                    '23689041a93c01fcae6173d1a03575803e020a3edc79c0b7eec62bf21827f5d0', 'CC0', 'Youri BRIAND'),
    'centre-europe-vehicle': ('Bariolage_Centre-Europe_(Variante_pour_véhicules).png',
                             'https://thumb.wikimedia.org/wikipedia/commons/thumb/9/9c/Bariolage_Centre-Europe_%28Variante_pour_v%C3%A9hicules%29.png/1920px-Bariolage_Centre-Europe_%28Variante_pour_v%C3%A9hicules%29.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                             'f793cdad814246867097e133b59d845bc30679c7a8c79dc2522ddef7b9fd1c64', 'CC0', 'Youri BRIAND'),
    'k20lq': ('K20LQ.png',
             'https://thumb.wikimedia.org/wikipedia/commons/thumb/3/34/K20LQ.png/1920px-K20LQ.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
             '0adb665b8bbe969cbedda65c5d0d0d1a044f819c9750711455224a087c88741e', 'CC BY-SA 4.0', 'Hieunguyen.e4'),
    'taz-07': ('TAZ_07.png',
              'https://thumb.wikimedia.org/wikipedia/commons/thumb/6/63/TAZ_07.png/1920px-TAZ_07.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
              'f944deb48fb95ca10ac132bcb2750e936c95cb9ca27b4bcd0b643d569d8f04b5', 'CC BY-SA 4.0', 'Fabrice Ram'),
    'lozenge': ('Lozenge_4.png',
               'https://upload.wikimedia.org/wikipedia/commons/7/77/Lozenge_4.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=original',
               '929d0e47d111d95553c05e39f10da3a25c5b154ba807ee52f44c20020b139066', 'CC0', 'unknown author (via flight-depot.com)'),
    'lozenge-night': ('Lozenge_5.png',
                     'https://upload.wikimedia.org/wikipedia/commons/7/7d/Lozenge_5.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=original',
                     'e9d7c138d95fae6354e351da64a231ad4a3a633d13cfa3741532711ea703e686', 'CC0', 'unknown author (via flight-depot.com)'),
    'rmp-woodland': ('RMP_Subdued_Woodland_pattern.jpg',
                    'https://thumb.wikimedia.org/wikipedia/commons/thumb/0/0f/RMP_Subdued_Woodland_pattern.jpg/1920px-RMP_Subdued_Woodland_pattern.jpg?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                    '2a48ee36ca466bb0dc1e9e6b1856559e63a18eadc7489da423075c96697743f4', 'CC0', 'Rizuan'),
    'type-07-urban': ('Type_07_urban.jpg',
                     'https://thumb.wikimedia.org/wikipedia/commons/thumb/6/60/Type_07_urban.jpg/960px-Type_07_urban.jpg?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                     '5e99ea029f0886153e1ce2ea17a809f7a63acf70bd29a9048f4a345c7d2e3670', 'CC BY-SA 4.0', 'GTRus'),
    'k07': ("People's_Army_of_Vietnam_-_K07_(Type_07)_camouflage_-_Ground_Force.jpg",
           'https://upload.wikimedia.org/wikipedia/commons/d/dd/People%27s_Army_of_Vietnam_-_K07_%28Type_07%29_camouflage_-_Ground_Force.jpg?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=original',
           '73c829f4d1652700daac05bbbd0c8dd6c4b8fd768be48e175b732d7a53690ab2', 'CC BY-SA 4.0', 'Hủ Tíu Mỳ Khô'),
    'k07-dark': ("People's_Army_of_Vietnam_K07_Ground_Force_Camoflauge_Vector_Version.svg",
                'https://thumb.wikimedia.org/wikipedia/commons/thumb/6/6d/People%27s_Army_of_Vietnam_K07_Ground_Force_Camoflauge_Vector_Version.svg/1920px-People%27s_Army_of_Vietnam_K07_Ground_Force_Camoflauge_Vector_Version.svg.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                '5bcbb0d9baec30e3360983f07f660e8d37b1e23edf5f68cc0a7e19774681c61f', 'CC BY 4.0', 'LeenoDT'),
    'k20': ("People's_Army_of_Vietnam_K20_Ground_Force_Camouflage_Vector_Version.svg",
           'https://thumb.wikimedia.org/wikipedia/commons/thumb/c/cd/People%27s_Army_of_Vietnam_K20_Ground_Force_Camouflage_Vector_Version.svg/1920px-People%27s_Army_of_Vietnam_K20_Ground_Force_Camouflage_Vector_Version.svg.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
           '6ca1e29d9b44a10bebea78cff9ca22ac456246819387a515071b9e168a4a8c69', 'CC BY 4.0', 'LeenoDT'),
    'k20-navy': ("People's_Army_of_Vietnam_K20_Navy_Camouflage_Vector_Version.svg",
                'https://thumb.wikimedia.org/wikipedia/commons/thumb/3/38/People%27s_Army_of_Vietnam_K20_Navy_Camouflage_Vector_Version.svg/1920px-People%27s_Army_of_Vietnam_K20_Navy_Camouflage_Vector_Version.svg.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                'ca2d69dd522f7f54efdc619c01b697aea479f13ea16e1ee5b83d43065ee27465', 'CC BY 4.0', 'LeenoDT'),
    'vehicle-pixel-2015': ('Ukrainian_military_vehicle_pixel_camouflage,_2015_pattern.svg',
                          'https://thumb.wikimedia.org/wikipedia/commons/thumb/f/f5/Ukrainian_military_vehicle_pixel_camouflage%2C_2015_pattern.svg/1920px-Ukrainian_military_vehicle_pixel_camouflage%2C_2015_pattern.svg.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                          '8197f1fe96058a517a10984719191c3c02af81c7b32bce229b856e642be80149', 'CC BY-SA 4.0', 'VileGecko'),
    'vehicle-pixel-2016': ('Ukrainian_military_vehicle_pixel_camouflage,_2016_pattern.svg',
                          'https://thumb.wikimedia.org/wikipedia/commons/thumb/5/53/Ukrainian_military_vehicle_pixel_camouflage%2C_2016_pattern.svg/1920px-Ukrainian_military_vehicle_pixel_camouflage%2C_2016_pattern.svg.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                          '6515f105bc5b732395d3ee1b5b0e1bf9efe9a2ef5c7406a408756b37997d03b0', 'CC BY-SA 4.0', 'VileGecko'),
    'vehicle-pixel-2021': ('Ukrainian_military_vehicle_pixel_camouflage,_2021_pattern.svg',
                          'https://thumb.wikimedia.org/wikipedia/commons/thumb/f/f7/Ukrainian_military_vehicle_pixel_camouflage%2C_2021_pattern.svg/1920px-Ukrainian_military_vehicle_pixel_camouflage%2C_2021_pattern.svg.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                          '468ac5a6006a1fdef25630848ddea8c7c571ed2cc1a57c22f380dc4d99b425ca', 'CC BY-SA 4.0', 'VileGecko'),
    'nobiax-31': ('https://opengameart.org/content/free-materials-pack-31-redux',
                 'https://opengameart.org/sites/default/files/3D_pattern_31.7z',
                 'c1aaf58c814246bb806e65aef907ce0a46374004697512dfdf169788b611e3d0', 'CC0', 'Nobiax (Yughues)'),
    'urban-blots': ('https://opengameart.org/content/camo-texture-pack-1',
                   'https://opengameart.org/sites/default/files/Untitled-1_5.png',
                   'a17bbc315ae4093ad33b780e4e5a48634d93b2076170d65da88a30b2f7516c3a', 'CC0', '6666'),
    'lime-spots': ('https://opengameart.org/content/camo-texture-pack-1',
                  'https://opengameart.org/sites/default/files/Untitled-2_0.png',
                  'e32ca88af002863d44b9ba465618cbe759e1bb5bef26e8219a804989458e1b04', 'CC0', '6666'),
    'blue-brush': ('https://opengameart.org/content/blue-camo-4k',
                  'https://opengameart.org/sites/default/files/blucamo4k.png',
                  'e8b4beeb8022727888b666e132ba767126fb07ccce04b6fcce339e292f64d260', 'CC BY 3.0', 'cron'),
    'woven-woodland': ('https://3dtextures.me/2019/07/30/fabric-camo-003/',
                      'https://drive.usercontent.google.com/download?export=download&id=1v5bDgRizyw8Mw_CgS8xztlHDlp4J21Hh',
                      '1f4bcb420dda2fb461e0f89d4a2fbb919711adf0df3bb109df47f6689bfbb24c', 'CC0', 'João Paulo (3dtextures.me)'),
    'urban-knit': ('https://3dtextures.me/2016/05/17/fabric-camo-001/',
                  'https://drive.usercontent.google.com/download?export=download&id=1zlfrTAaWWj8xGXb0qGAyy-fBGEJLw3Bv',
                  '59c695e70eb1b1238343ba8617231e05481be92abd5ad3b58370994c04af15ec', 'CC0', 'João Paulo (3dtextures.me)'),
    'star-forest': ('0_0_0_Exército_do_Lula_-_camuflagem_floresta.svg',
                   'https://thumb.wikimedia.org/wikipedia/commons/thumb/5/5d/0_0_0_Ex%C3%A9rcito_do_Lula_-_camuflagem_floresta.svg/1920px-0_0_0_Ex%C3%A9rcito_do_Lula_-_camuflagem_floresta.svg.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                   'bda6816f32063381d1999e030390716db00c47e23ae1827c074d91505c614dd5', 'CC BY-SA 4.0', 'Eugenio Hansen, OFS'),
    'star-ember': ('0_0_0_Exército_do_Lula_-_camuflagem_bombeiros.svg',
                  'https://thumb.wikimedia.org/wikipedia/commons/thumb/d/de/0_0_0_Ex%C3%A9rcito_do_Lula_-_camuflagem_bombeiros.svg/1920px-0_0_0_Ex%C3%A9rcito_do_Lula_-_camuflagem_bombeiros.svg.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                  '385c75cf9f44aff758b68e0957182ed501c02fb01cc967fe0a20a0a6f00248a4', 'CC BY-SA 4.0', 'Eugenio Hansen, OFS'),
    'marine-woodland': ('Armea_kamuflado_-_mararmea_1.svg',
                       'https://thumb.wikimedia.org/wikipedia/commons/thumb/9/98/Armea_kamuflado_-_mararmea_1.svg/1920px-Armea_kamuflado_-_mararmea_1.svg.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                       '8ff49afdd992442c5c650f9e677cc1e0dd607c4fd4847958256334a406f5f831', 'CC BY-SA 4.0', 'Eugenio Hansen, OFS'),
    'urban-woodland': ('Armea_kamuflado_-_urba_2.svg',
                      'https://thumb.wikimedia.org/wikipedia/commons/thumb/f/ff/Armea_kamuflado_-_urba_2.svg/1920px-Armea_kamuflado_-_urba_2.svg.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                      'ef91be61c50f0d4cfc580871ad4e528fe146f9402372ef2ab76511a00ac82f0b', 'CC BY-SA 4.0', 'Eugenio Hansen, OFS'),
    'hazard-pixel': ('Armea_kamuflado_-_UTFPR.svg',
                    'https://thumb.wikimedia.org/wikipedia/commons/thumb/2/2c/Armea_kamuflado_-_UTFPR.svg/1920px-Armea_kamuflado_-_UTFPR.svg.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                    '75c087bfb67b30b985b10f9c45350f10eafd2592be6fd5c807e079c0d8130b0b', 'CC BY-SA 4.0', 'Eugenio Hansen, OFS, after Aleksey Belousov'),
    'teal-pixel': ('Armea_kamuflado_-_turkiza.svg',
                  'https://thumb.wikimedia.org/wikipedia/commons/thumb/5/57/Armea_kamuflado_-_turkiza.svg/1920px-Armea_kamuflado_-_turkiza.svg.png?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=thumbnail',
                  '7ac196cfb0d2ae4527237ff49a842bb0ab68325dd0a9b802077ab56541b7a17b', 'CC BY-SA 4.0', 'Eugenio Hansen, OFS, after Aleksey Belousov'),
    'ivan-all-terrain': (IVAN + '1579452059646693467', 'ivan/all-terrain.webp',
        'b5171ac902d1bc5ec20b678c5666fd5eaac60ce0a4565dc5a2895839b7f7c233', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-arid-lizard': (IVAN + '1579452492851454063', 'ivan/arid-lizard.webp',
        '5432f4f0b53b82b3e4a0e88c3191cd3106a1d4108a394b5e88d96093d9981764', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-ash-rain': (IVAN + '1579453642870755390', 'ivan/ash-rain.webp',
        '10b940a69f11024bb7bc37e37c0d346a40ff8dcbaf1b8ffeae989857fd02c1cb', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-autumn-flecktarn': (IVAN + '1579455610573820014', 'ivan/autumn-flecktarn.webp',
        '1f747cde87d53ce0c03cd3d2483a8d748381c53a83609ddc8c83fcdb405b3867', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-balkan-dpm': (IVAN + '1579456260045152288', 'ivan/balkan-dpm.webp',
        'aa8ccd8567c835ba54618efb20fcae60691ce28e9cdcfa8f98293b36cffc15a5', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-balkan-splinter': (IVAN + '1579456881242406957', 'ivan/balkan-splinter.webp',
        '75f58413f32748a57761c3cbdd5a53b2ff41a44d20a251b0c565379a6ab4fc5e', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-blue-tiger-stripe': (IVAN + '1579458416521252906', 'ivan/blue-tiger-stripe.webp',
        'ac57eb9af9a29a6ba0bd0f9815cf0a5561c3202f50c700a1c34f12b5f77fba8e', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-brushstroke': (IVAN + '1579459616725532792', 'ivan/brushstroke.webp',
        'f667faafacfea00bdbfd4923da2955b2e7ca0177b8283020e142705da71c375d', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-buntfarben-1918': (IVAN + '1579460359205425298', 'ivan/buntfarben-1918.webp',
        '03dbce949488cf4a8f0d61703d8d9a1db9f4cf581bebc03f39a7ea3410a07d11', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-butan': (IVAN + '1579460884261249065', 'ivan/butan.webp',
        'dd8cbfff051dd2dd4c39ef6452ed9668a30c17861e03be711cbd07018748adaa', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-danube-leaf': (IVAN + '1579462674369093675', 'ivan/danube-leaf.webp',
        '8e4d78985b1d964a5d26e463468bd12a1b453253a248b084bff67b88a086ad3d', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-dubok': (IVAN + '1579463093426069644', 'ivan/dubok.webp',
        'ea74073a5020e0bbac4b33ab8284c786fa88aca6245f1beeeac1cb56488bd2e5', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-dg3': (IVAN + '1579463593550815322', 'ivan/dg3.webp',
        'f42cc76fac05af080d2804c1896c56b67f684195857a70b3c716f8ed48561532', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-duck-hunter': (IVAN + '1579463824124153916', 'ivan/duck-hunter.webp',
        '95b410d7da2e04aae0ff757eb3f168f482c3b86b9b31c22885a1576eee8e0dbe', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-dune-chip': (IVAN + '1579464369568358443', 'ivan/dune-chip.webp',
        'e8db68b5397b5793dd124cf5ad570142311d377d84a7eee94f18b687f2120e7d', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-erdl-highland': (IVAN + '1579465022902501406', 'ivan/erdl-highland.webp',
        '1b5a69ad446d5881d469d4f50ead88142af842aca4a8c4e816c3781b3df872a2', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-erdl-lowland': (IVAN + '1579465168784466143', 'ivan/erdl-lowland.webp',
        '8444d08c26533b62af30f70ee33fde8b2374c65e119944221340ecdec56113a2', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-fab-lizard': (IVAN + '1579465799066718218', 'ivan/fab-lizard.webp',
        'f29898e6658d0d8ef7f9bae514a08705506e599dc6142968bb8ad8a8b57fae63', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-frogskin': (IVAN + '1579466640242901053', 'ivan/frogskin.webp',
        '550e17a6ff341199eaa6ddd19ff8deb8e04d155caa4279d1dfe00af50b022556', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-jgsdf-desert': (IVAN + '1579466995600986114', 'ivan/jgsdf-desert.webp',
        '7eb75e89d06fe63bdd276fb9ad64f567b3f37b9d8d9ab2850441ddf2b57e86e9', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-jgsdf-type-ii': (IVAN + '1579467508237213837', 'ivan/jgsdf-type-ii.webp',
        '6eaf603e13f3ac5e5646ce1a06f976669dd362ce559128051b314560a751266d', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-jgsdf-winter': (IVAN + '1579468783607877794', 'ivan/jgsdf-winter.webp',
        '6ad9fea7caeb83ada3bdd3ca03f91e498221e7e1a45333a773dcf5eff03ae42b', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-m-01-desert': (IVAN + '1579470445508567191', 'ivan/m-01-desert.webp',
        'e8d1cb4b96ecb99723f5639b2d77dec90984f4e38ef5bd6a340ebf9eb6327086', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-m-84': (IVAN + '1579471025492590703', 'ivan/m-84.webp',
        '301c2a6101414ff31f675b7324aca7ae09aac1f06fbcee9a88a05bd4a948f504', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-m05-snow': (IVAN + '1579471552087326745', 'ivan/m05-snow.webp',
        'f09cc350ccb04fb49949533402fcc8b0f11be58f02c086adb89f68b110ba8b16', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-m05-woodland': (IVAN + '1579471973946232834', 'ivan/m05-woodland.webp',
        '8ce893c9a927a620ca31fa047b779a1970b48db5ed1b118214013d0bd236d27d', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-m81-woodland': (IVAN + '1579472296698060932', 'ivan/m81-woodland.webp',
        '131549862896fc2c05a2e399d8401380f769fd76346e91eac67c81554c3858e6', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-m90': (IVAN + '1579472718926192653', 'ivan/m90.webp',
        '9ffa0436a66b16ae80e6dbed61de5d9f7207e820cfb8fd83b531fb3c8b4f40eb', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-m90k': (IVAN + '1579472924631371871', 'ivan/m90k.webp',
        '4cc7a80b9b16e0365e3eb3d1b7ff9f1df2bf96ba28909f78384aaaadd7614e6d', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-mm-14': (IVAN + '1579473408612114552', 'ivan/mm-14.webp',
        '97b35a5bae0f3a53a2fadfa2302cddac9e25722823a29b64e6651ba1575a04ec', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-obh': (IVAN + '1579477298199928842', 'ivan/obh.webp',
        '3b2912efd885763b613c67bd748dff46469707d20d1cd57b7b418ca8030f55fb', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-pantera': (IVAN + '1579478075895185448', 'ivan/pantera.webp',
        '01b1ef6740a238079d597e70dfb7340504657abe8ec751dcbe285e49c217d6e7', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-pantera-desert': (IVAN + '1579478594147852420', 'ivan/pantera-desert.webp',
        'f29f1bf563f5d1803c65acba3e3d06c82841bf88cad9ba05a719ba26711ce775', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-sandstone': (IVAN + '1579479501769801789', 'ivan/sandstone.webp',
        '3f0b7974bb2378eee6ac38d53b103248ac8867c32edcc79328b738ffc0c53f46', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-taz-83': (IVAN + '1579481044439138354', 'ivan/taz-83.webp',
        '0fbfbd2f7a3f4eaa67dc32e3e86c572cb9478bbcabca9ce2fe7321590a803a81', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-three-color-desert': (IVAN + '1579481370030379129', 'ivan/three-color-desert.webp',
        'e5661c96c4cea884835ee691c8e4490b76099cbcb3772b1050df1e26600756a5', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-tropentarn': (IVAN + '1579481958705004544', 'ivan/tropentarn.webp',
        '682b18a25ee9afd922864df9578003736fba9a9cd3feaae9270438592abb8a28', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-type-07-arid': (IVAN + '1579482314117742645', 'ivan/type-07-arid.webp',
        '02bc62b01c1a68e2b2075697e03c7b60436a3763e9a878cc8eb149b33c7a5a95', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-type-07-universal': (IVAN + '1579482537439396050', 'ivan/type-07-universal.webp',
        '795ce46910d13581390893dc154b04e55df164460885601ab5435e4b50a2e845', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-urban-brush': (IVAN + '1579483317944717452', 'ivan/urban-brush.webp',
        'db97bc2100a173a785d0bfeb9b5927c9bdf820bea6c569257db942bd5c4b9af8', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-urban-flecktarn': (IVAN + '1579483956062195712', 'ivan/urban-flecktarn.webp',
        'bd06ede1c7d5839c2e37bff7baa8afe75c6d5b896f7fcd3834ad477ea41e64f5', IVAN_TERMS, 'Ivan The Flamethrower'),
    'ivan-vegetato-desert': (IVAN + '1579485024334516364', 'ivan/vegetato-desert.webp',
        '8dc9fd6fbd6b7d1e0fb317b2bd61d10b48c9a80ead5aa4ef43736f844d35f975', IVAN_TERMS, 'Ivan The Flamethrower'),
}


def seam(cost):
    """The top-to-bottom path of least summed cost through a rows x columns array."""
    rows, cols = cost.shape
    total = cost.copy()
    back = np.zeros((rows, cols), int)
    for r in range(1, rows):
        prev = total[r - 1]
        options = np.stack([np.r_[np.inf, prev[:-1]], prev, np.r_[prev[1:], np.inf]])
        step = options.argmin(0)
        back[r] = np.arange(cols) + step - 1
        total[r] += options.min(0)
    path = np.zeros(rows, int)
    path[-1] = total[-1].argmin()
    for r in range(rows - 1, 0, -1):
        path[r - 1] = back[r, path[r]]
    return path


def wrap_columns(crop, n):
    """rows x (n + o) -> rows x n whose last column continues into its first.

    The first o columns take the o columns past n left of a least-difference seam,
    so the tile's right edge meets the pixels that followed it in the swatch."""
    o = crop.shape[1] - n
    after, start = crop[:, n:], crop[:, :o]
    path = seam(np.abs(after.astype(np.int32) - start).sum(2).astype(np.float64))
    tile = crop[:, :n].copy()
    take = np.arange(o)[None, :] < path[:, None]
    tile[:, :o][take] = after[take]
    return tile


def periodic(crop, n):
    """(n + o) x (n + o) swatch crop -> n x n tile that wraps on both axes."""
    rows = wrap_columns(crop, n)
    return wrap_columns(rows.transpose(1, 0, 2), n).transpose(1, 0, 2)


def source_pixels(sources, ref):
    """The RGB pixels of a source ('name', or 'name::member' of an archive), its bytes checked."""
    name, _, member = ref.partition('::')
    file, _, digest = SWATCHES[name][:3]
    data = (sources / name).read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(f'{sources / name}: not the expected {file}')
    if member and data[:2] == b'PK':
        data = zipfile.ZipFile(io.BytesIO(data)).read(member)
    elif member:
        data = subprocess.run(['7z', 'x', '-so', name, member], cwd=sources, check=True,
                              capture_output=True).stdout
    with Image.open(io.BytesIO(data)) as image:
        return np.asarray(image.convert('RGB'))


def quilt(pixels, disc, avoid, side, block, overlap, seed, step=4, pool=.04):
    """A side x side tile that wraps on both axes, stitched from block x block crops of a round picture.

    disc: (cx, cy, r), the circle the crops stay inside; avoid: (x0, y0, x1, y1) boxes no crop may
    touch (with 4 px to spare). Blocks are laid on a grid of side / (block - overlap) per axis, the
    last row and column overlapping the first. Each takes, at random among the 4% best, a crop whose
    overlaps with what is already laid differ least (crops near ones already used count worse); it is
    cut in along the least-difference path through each overlap and feathered over about 2 px."""
    cx, cy, r = disc
    src = pixels.astype(np.float32)
    rows, cols = np.mgrid[:src.shape[0], :src.shape[1]]
    valid = (cols - cx) ** 2 + (rows - cy) ** 2 <= r ** 2
    for x0, y0, x1, y1 in avoid:
        valid[y0 - 4:y1 + 4, x0 - 4:x1 + 4] = False
    spots = [(x, y) for y in range(int(cy - r), int(cy + r) - block, step)
             for x in range(int(cx - r), int(cx + r) - block, step) if valid[y:y + block, x:x + block].all()]
    stride = block - overlap
    count = side // stride
    if count * stride != side:
        raise ValueError('the tile side must be a whole number of strides')
    rng = np.random.default_rng(seed)
    out = np.zeros((side, side, 3), np.float32)
    laid = np.zeros((side, side), bool)
    used = []
    for j in range(count):
        for i in range(count):
            ys = (j * stride + np.arange(block)) % side
            xs = (i * stride + np.arange(block)) % side
            old = out[np.ix_(ys, xs)]
            seen = laid[np.ix_(ys, xs)]
            costs = []
            for x, y in spots:
                crop = src[y:y + block, x:x + block]
                cost = (((crop - old) ** 2).sum(2) * seen).sum() / max(seen.sum(), 1)
                near = sum(1 for ux, uy in used if abs(ux - x) < block * .6 and abs(uy - y) < block * .6)
                costs.append(cost * (1 + .6 * near))
            costs = np.array(costs)
            pick = np.flatnonzero(costs <= np.quantile(costs, pool)) if seen.any() else np.arange(len(spots))
            x, y = spots[rng.choice(pick)]
            used.append((x, y))
            crop = src[y:y + block, x:x + block]
            diff = ((crop - old) ** 2).sum(2)
            take = np.ones((block, block), bool)
            span = np.arange(block)
            if seen[:, :overlap].all():
                take &= span[None, :] > seam(diff[:, :overlap].astype(np.float64))[:, None]
            if seen[:, block - overlap:].all():
                take &= span[None, :] < (block - overlap + seam(diff[:, block - overlap:].astype(np.float64)))[:, None]
            if seen[:overlap, :].all():
                take &= span[:, None] > seam(diff[:overlap, :].T.astype(np.float64))[None, :]
            if seen[block - overlap:, :].all():
                take &= span[:, None] < (block - overlap + seam(diff[block - overlap:, :].T.astype(np.float64)))[None, :]
            alpha = np.where(seen, gaussian_filter(take.astype(np.float32), 2.0), 1.0)[:, :, None]
            out[np.ix_(ys, xs)] = alpha * crop + (1 - alpha) * old
            laid[np.ix_(ys, xs)] = True
    return np.clip(np.rint(out), 0, 255).astype(np.uint8)


def cut(sources, how):
    """The tile a row's swatch tuple describes; a trailing dict gives swatch()'s keyword options."""
    if isinstance(how[-1], dict):
        return swatch(sources, *how[:-1], **how[-1])
    return swatch(sources, *how)


def swatch(sources, name, x=None, y=None, n=None, overlap=None, repeats=False, light=0, *, stitch=None):
    """stitch: quilt()'s options, for a tile stitched from crops at the swatch's own scale, kept at
    its own size when that is at least 512 px (the game's camouflage textures), else scaled to 512."""
    pixels = source_pixels(sources, name)
    if stitch:
        tile = Image.fromarray(quilt(pixels, **stitch))
        return tile if tile.width >= 512 else tile.resize((512, 512), Image.Resampling.LANCZOS)
    if x is None:
        # A seamless tile: used whole (its largest square from the top left).
        side = min(pixels.shape[:2])
        return Image.fromarray(pixels[:side, :side]).resize((SIZE, SIZE), Image.Resampling.LANCZOS)
    if light:
        # A photograph: divide out its broad light and shade (a blur of light radius) at constant mean.
        values = pixels.astype(np.float32)
        shade = gaussian_filter(values.mean(2), light, mode='reflect')
        pixels = np.clip(np.rint(values * (shade.mean() / shade)[:, :, None]), 0, 255).astype(np.uint8)
    span = n + overlap
    if repeats:
        # The swatch is itself a repeat: the crop may run over its edges.
        crop = pixels.take(range(y, y + span), 0, mode='wrap').take(range(x, x + span), 1, mode='wrap')
    else:
        crop = pixels[y:y + span, x:x + span]
    if crop.shape[:2] != (span, span):
        raise ValueError(f'{name}: crop outside the swatch')
    return Image.fromarray(periodic(crop, n)).resize((SIZE, SIZE), Image.Resampling.LANCZOS)


# id (the item; 3107-3110 were drawn studies, dropped 2026-11-26), slug, name, family, description,
# and the swatch: (name, x, y, n, overlap[, repeats[, light]][, {keyword options}]), or (name,) for a
# seamless tile used whole
ROWS = [
    (3099, 'lizard', 'French Lizard', 'Lizard',
     'The French lizard pattern: brushed horizontal strokes of green and brown over a pale ground, from a 1950s French swatch.',
     ('lizard', 1280, 0, 1500, 200)),
    (3100, 'erdl-highland', 'ERDL Highland', 'ERDL',
     "The U.S. ERDL highland: brown-dominant leaf shapes in brown, green and khaki with black branches, from Ivan's picture.",
     ('ivan-erdl-highland', 2276, 4, 1380, 172)),
    (3101, 'three-color-desert', 'Three-Color Desert', 'Desert Tricolor',
     "The U.S. three-color desert: broad khaki clouds and thin brown ridges on sand, from Ivan's picture.",
     ('ivan-three-color-desert', 939, 3, 550, 68)),
    (3102, 'urban-brush', 'All-Over Brush Urban', 'All-Over Brush',
     "The U.S. Army's All-Over Brush Urban, a 2002 trial pattern: black, grey and olive dry-brush marks, from Ivan's picture.",
     ('ivan-urban-brush', 923, 656, 2000, 250)),
    (3103, 'centre-europe', 'BTE', 'Centre Europe',
     "France's Bariolage Théâtre Européen (Centre Europe): wide horizontal shapes in green, brown, sand and black, from the French swatch.",
     ('cce', 384, 0, 1091, 128, True)),
    (3104, 'all-terrain', 'BME', 'Multi-Environment',
     "France's Bariolage Multi-Environnement: layered sand, olive and brown with small bright flecks, from Ivan's redrawing of the French swatch.",
     ('ivan-all-terrain', 1125, 33, 2250, 300)),
    (3105, 'danube-leaf', 'HUNCAM 2015M', 'Leaf Mosaic',
     "Hungary's HUNCAM 2015M: interlocking leaf shapes in ochre, olive and brown with pale veins, from Ivan's picture.",
     ('ivan-danube-leaf', 23, 23, 3600, 450)),
    (3106, 'brushstroke', 'Rhodesian Brushstroke', 'Brushstroke',
     "Rhodesia's brushstroke pattern: broad brown and green dry-brush strokes on sand, from Ivan's picture.",
     ('ivan-brushstroke', 1125, 225, 3600, 450)),
    (3111, 'tropentarn', 'Wüstentarn', 'Desert Fleck',
     "Germany's Wüstentarn: brown and dark green flecks on sand, from Ivan's picture.",
     ('ivan-tropentarn', 1139, 56, 2000, 250)),
    (3112, 'balkan-dpm', 'Bulgarian DPM', 'Disruptive Pattern',
     "Bulgaria's DPM: interlocking brush shapes in green, brown, black and pale sage, from Ivan's picture.",
     ('ivan-balkan-dpm', 1148, 635, 1600, 200)),
    (3113, 'balkan-splinter', 'Bulgarian Splinter 1979', 'Splinter Rain',
     "Bulgaria's splinter pattern of 1979: green and brown splinters on a khaki ground with rain marks, from Ivan's picture.",
     ('ivan-balkan-splinter', 200, 6, 900, 112)),
    (3114, 'nfp-blue', 'NFP Blue', 'Mottle',
     'Fine navy and slate mottling, from the Dutch M19 NFP Blue pattern.',
     ('nfpblue', 0, 0, 740, 90)),
    # Added 2026-11-26: the owner's picks of the real-pattern candidates.
    (3115, 'pantera', 'wz. 93 Pantera', 'Woodland',
     "Poland's wz. 93 Pantera: olive, green, brown and black blotches, from Ivan's picture.",
     ('ivan-pantera', 1233, 5, 1450, 180)),
    (3116, 'pantera-desert', 'wz. 2000 Desert Pantera', 'Woodland',
     "Poland's desert Pantera, wz. 2000: sand, khaki, brown and dark green blotches, from Ivan's picture.",
     ('ivan-pantera-desert', 1233, 5, 1450, 180)),
    (3117, 'puma', 'Puma', 'Leopard Spot',
     'Small olive and brown cells over khaki, from the Polish wz. 89 Puma drawing.',
     ('puma', 126, 153, 1497, 187)),
    (3118, 'moro', 'Moro', 'Woodland',
     'Large black, brown and sand shapes on khaki, from a Polish Moro fabric drawing.',
     ('moro', 329, 98, 1123, 140)),
    (3119, 'm-84', 'M/84', 'Fleck',
     "Denmark's M/84: dark green, light green and black flecks on green, from Ivan's picture.",
     ('ivan-m-84', 1089, 6, 2090, 260)),
    (3120, 'm-01-desert', 'M/01 Desert', 'Fleck',
     "Denmark's M/01 desert: brown and dark green flecks on sand, from Ivan's picture.",
     ('ivan-m-01-desert', 1089, 6, 2090, 260)),
    (3121, 'duck-hunter', 'Duck Hunter', 'Spot',
     "The commercial U.S. duck hunter spot pattern: brown, olive and green spots on sand, from Ivan's picture.",
     ('ivan-duck-hunter', 1035, 587, 1800, 225)),
    (3122, 'frogskin', 'M1942 Frogskin', 'Spot',
     "The U.S. M1942 frogskin: brown and green spots on pale olive, from Ivan's picture of the Marine Corps coverall print.",
     ('ivan-frogskin', 698, 698, 2400, 300)),
    (3123, 'taz-83', 'TAZ 83', 'Alpine Dot',
     "Switzerland's TAZ 83 Alpenflage: red, green, black and cream dabs on beige, from Ivan's picture.",
     ('ivan-taz-83', 581, 698, 2400, 300)),
    (3124, 'taz-83-ii', 'TAZ 83 II', 'Alpine Dot',
     'A second TAZ 83 swatch: the same red, green and brown dabs on a more worn cloth.',
     ('taz-83-ii', 404, 60, 715, 89)),
    (3125, 'arid-lizard', 'Greek Lizard', 'Lizard',
     "Greece's lizard pattern: brushed horizontal strokes of green and brown on pale green, from Ivan's picture.",
     ('ivan-arid-lizard', 755, 3, 880, 110)),
    (3126, 'sandstone', 'M81 Afghan NDS', 'Woodland',
     "The M81 woodland in dark sand colours, as Afghanistan's National Directorate of Security wore it: black, brown, grey and tan shapes, from Ivan's picture.",
     ('ivan-sandstone', 1485, 9, 1000, 125)),
    (3127, 'vegetato-desert', 'Vegetato Deserto', 'Mottle',
     "Italy's Mimetico Vegetato Deserto: brown, ochre, sage and pale grey mottling, from Ivan's picture.",
     ('ivan-vegetato-desert', 1035, 1035, 1800, 225)),
    (3128, 'dubok', 'Butan-U', 'Woodland',
     "Ukraine's Butan-U (Dubok): black, brown and pale green blotches, from Ivan's picture.",
     ('ivan-dubok', 116, 366, 1300, 160)),
    (3129, 'butan', 'Transnistrian Butan', 'Woodland',
     "Transnistria's Butan: green and brown blotches on ochre, from Ivan's picture.",
     ('ivan-butan', 195, 127, 1550, 194)),
    (3130, 'jgsdf-type-ii', 'Jietai Dots', 'Fleck',
     "Japan's Jietai dots (the JGSDF Type II): fine green, brown and khaki mottling with black dots, from Ivan's picture.",
     ('ivan-jgsdf-type-ii', 951, 6, 1950, 244)),
    (3131, 'jgsdf-desert', 'Desert Jietai Dots', 'Fleck',
     "Japan's desert Jietai dots: fine sand and khaki mottling with dark brown dots, from Ivan's picture.",
     ('ivan-jgsdf-desert', 951, 6, 1950, 244)),
    (3132, 'jgsdf-winter', 'Jietai Dots Winter', 'Fleck',
     "Japan's Jietai dots as printed on waterproof winter wear, its green and brown swapped, from Ivan's picture.",
     ('ivan-jgsdf-winter', 951, 6, 1950, 244)),
    (3133, 'tropentarn-ii', 'Wüstentarn II', 'Desert Fleck',
     "Germany's Wüstentarn again: brown and green flecks on pale sand, from a drawing.",
     ('tropentarn-ii', 76, 52, 680, 85)),
    (3134, 'urban-flecktarn', 'wz. AT-1 Plamiak', 'Fleck',
     "Poland's wz. AT-1 Plamiak, an urban flecktarn: grey, slate and pale grey flecks, from Ivan's picture.",
     ('ivan-urban-flecktarn', 703, 267, 1500, 187)),
    (3135, 'rust-flecktarn', 'Rust Flecktarn', 'Fleck',
     'Grey, black and rust-orange flecks on white, from a drawing of a flecktarn variant.',
     ('rust-flecktarn', 76, 52, 680, 85)),
    (3136, 'savanna-flecktarn', 'Savanna Flecktarn', 'Fleck',
     'Green, brown and tan flecks on khaki, from a drawing of a flecktarn variant.',
     ('savanna-flecktarn', 76, 52, 680, 85)),
    (3137, 'autumn-flecktarn', 'Autumn Flecktarn', 'Fleck',
     "An invented flecktarn colouring, no army's pattern: grey-green, orange-brown, dark green and black flecks, from Ivan's picture.",
     ('ivan-autumn-flecktarn', 1476, 393, 1400, 175)),
    (3138, 't-99-winter', 'T/99 Winter', 'Fleck',
     'Green and coral flecks on white, from a Danish T/99 winter swatch.',
     ('t-99-winter', 436, 60, 684, 85)),
    (3139, 'nfp-green', 'NFP Green', 'Mottle',
     "The Netherlands' M19 NFP Green: fine green, brown and khaki mottling, from the Dutch pattern.",
     ('nfp-green', 129, 36, 499, 62)),
    (3140, 'nfp-multitone', 'NFP Tan', 'Mottle',
     "The Netherlands' M19 NFP Tan: fine sand, khaki, green and brown mottling, from the Dutch pattern (filed on Commons as NFP Multitone).",
     ('nfp-multitone', 273, 36, 499, 62)),
    (3141, 'nfp-cloth', 'NFP Green Fabric', 'Mottle',
     "The Netherlands' NFP Green as printed: green and brown mottling on folded cloth, from a photograph of the fabric.",
     ('nfp-cloth', 114, 84, 998, 124)),
    (3142, 'm90', 'M90', 'Splinter',
     "Sweden's M90: hard-edged splinters of green, olive, khaki and dark violet, from Ivan's picture.",
     ('ivan-m90', 1783, 717, 1000, 125)),
    (3143, 'm90k', 'M90K', 'Splinter',
     "Sweden's desert M90K: hard-edged sand, khaki, grey-violet and brown splinters, from Ivan's picture.",
     ('ivan-m90k', 1783, 717, 1000, 125)),
    (3144, 'm81-woodland', 'M81 Woodland', 'Woodland',
     "The U.S. M81 woodland: green, brown, khaki and black shapes, from Ivan's picture.",
     ('ivan-m81-woodland', 1205, 1205, 1500, 187)),
    (3145, 'erdl-lowland', 'ERDL Lowland', 'ERDL',
     "The U.S. ERDL lowland: green-dominant leaf shapes in green, light green and brown with black branches, from Ivan's picture.",
     ('ivan-erdl-lowland', 2276, 4, 1380, 172)),
    (3146, 'daguet', 'Daguet', 'Centre Europe',
     'Wide horizontal shapes in sand, ochre and brown, from the French Daguet swatch.',
     ('daguet', 56, 36, 468, 58)),
    (3147, 'snow-terrain', 'Snow Terrain', 'Multi-Environment',
     'Layered white, pale grey and grey shapes, from the snow version of the French BME swatch.',
     ('snow-terrain', 890, 60, 815, 101)),
    (3148, 'centre-europe-vehicle', 'Centre Europe Vehicle', 'Centre Europe',
     'Very large green, brown and black shapes, from the vehicle version of the French CCE swatch.',
     ('centre-europe-vehicle', 144, 108, 1496, 187)),
    (3149, 'k20lq', 'K20LQ', 'Woodland',
     'Dark green, red-brown and teal woodland shapes, from the K20LQ drawing.',
     ('k20lq', 144, 711, 1497, 187)),
    (3150, 'taz-07', 'Südtarn', 'Blotch',
     "Switzerland's Südtarn, the desert TAZ 90: soft grey, pink and green blotches, from a drawing.",
     ('taz-07', 192, 120, 1371, 171)),
    (3151, 'dg3', 'DG-3-1', 'Digital Mottle',
     "The U.S. DG-3-1, a digital prototype: fine olive, brown and tan digital mottling, from Ivan's picture.",
     ('ivan-dg3', 23, 23, 3600, 450)),
    (3152, 'fab-lizard', 'Brazilian Air Force Lizard', 'Lizard',
     "The Brazilian Air Force lizard: dark grey, brown and green brush strokes on khaki, from Ivan's picture.",
     ('ivan-fab-lizard', 1158, 6, 1580, 200)),
    (3153, 'm05-woodland', 'M05 Maastokuvio', 'Fractal Pixel',
     "Finland's M05 maastokuvio: fine green, brown and black pixel clusters, from Ivan's picture.",
     ('ivan-m05-woodland', 1675, 2, 2290, 285)),
    (3154, 'm05-snow', 'M05 Lumikuvio', 'Fractal Pixel',
     "Finland's M05 lumikuvio, its snow pattern: grey pixel clusters on white, from Ivan's picture.",
     ('ivan-m05-snow', 1675, 2, 2290, 285)),
    (3155, 'lozenge', 'Lozenge', 'Lozenge',
     'Irregular hexagons of violet, green, blue and ochre, from a drawing of WWI German lozenge fabric.',
     ('lozenge', 24, 90, 337, 42)),
    (3156, 'lozenge-night', 'Lozenge Night', 'Lozenge',
     'Smaller hexagons in dark violet, blue, red and grey, from a drawing of WWI German night lozenge.',
     ('lozenge-night', 30, 34, 343, 42)),
    (3157, 'buntfarben-1918', 'Buntfarbenanstrich 1918', 'Polygon',
     "Germany's Buntfarbenanstrich of 1918: ochre, brown and green polygons edged in black, from Ivan's picture.",
     ('ivan-buntfarben-1918', 1, 1, 910, 113)),
    (3158, 'obh', 'Tarndruck Neu 2019', 'Fleck',
     "Austria's Tarndruck Neu of 2019: sand, green, grey and black flecks in horizontal bands, from Ivan's picture.",
     ('ivan-obh', 1438, 26, 2350, 290)),
    (3159, 'blue-tiger-stripe', 'USAF Tigerstripe 2002', 'Tiger Stripe',
     "The U.S. Air Force's experimental tigerstripe of 2002: navy, olive and white stripes on grey, from Ivan's picture.",
     ('ivan-blue-tiger-stripe', 1035, 56, 1800, 225)),
    (3160, 'rmp-woodland', 'RMP Woodland', 'Woodland',
     'Soft grey-green, olive and khaki woodland shapes, from a photograph of Malaysian RMP fabric.',
     ('rmp-woodland', 112, 98, 1123, 140)),
    (3161, 'type-07-universal', 'Type 07 Universal', 'Digital',
     "China's Type 07 universal: green, grey, brown and black digital fleck, from Ivan's picture.",
     ('ivan-type-07-universal', 1038, 2, 530, 66)),
    (3162, 'type-07-arid', 'Type 07 Arid', 'Digital',
     "China's Type 07 arid: brown, tan, sand and black digital fleck, from Ivan's picture.",
     ('ivan-type-07-arid', 1038, 2, 530, 66)),
    (3163, 'type-07-urban', 'Type 07 Urban', 'Digital',
     'The Chinese Type 07 arid print again, in cooler light: grey, black and khaki digital fleck, from a swatch filed as Type 07 urban.',
     ('type-07-urban', 64, 64, 748, 93)),
    (3164, 'k07', 'K07', 'Woodland',
     'Vivid green, red-brown and yellow woodland shapes, from a photograph of Vietnamese K07 fabric.',
     ('k07', 42, 54, 562, 70)),
    (3165, 'k07-dark', 'K07 Dark', 'Woodland',
     'Dark green, brown and khaki woodland shapes, from a vector drawing of the Vietnamese K07.',
     ('k07-dark',)),
    (3166, 'k20', 'K20', 'Brushstroke',
     'Green, khaki, navy and brown brush shapes, from a vector drawing of the Vietnamese K20.',
     ('k20',)),
    (3167, 'k20-navy', 'K20 Navy', 'Brushstroke',
     'Blue, pale blue and brown brush shapes, from a vector drawing of the Vietnamese K20 navy pattern.',
     ('k20-navy',)),
    (3168, 'vehicle-pixel-2015', 'Vehicle Pixel 2015', 'Digital',
     'Large olive, cream and black pixel blocks, from a drawing of the Ukrainian 2015 vehicle pattern.',
     ('vehicle-pixel-2015',)),
    (3169, 'vehicle-pixel-2016', 'Vehicle Pixel 2016', 'Digital',
     'Large olive, cream, black and brown pixel blocks, from a drawing of the Ukrainian 2016 vehicle pattern.',
     ('vehicle-pixel-2016',)),
    (3170, 'vehicle-pixel-2021', 'Vehicle Pixel 2021', 'Digital',
     'Large olive, sand, cream and grey pixel blocks, from a drawing of the Ukrainian 2021 vehicle pattern.',
     ('vehicle-pixel-2021',)),
    # Made from Ivan's picture of the original Strichtarn on 2026-12-10; until then a SnowyCocoon tile of art/.
    (2850, 'ash-rain', 'Strichtarn', 'Rain Streak',
     "East Germany's Strichtarn: thin brown rain strokes on a field-grey ground, from Ivan's picture.",
     ('ivan-ash-rain', 11, 11, 1800, 225)),
]

# Rows of artists/catalog.tsv: camouflage textures drawn by artists (artists/SOURCES.txt).
ARTIST_ROWS = [
    (3171, 'shard-forest', 'Shard Forest', 'Shards',
     'Torn shards of dark green and brown with soft painted shading, by Nobiax.',
     ('nobiax-31::pattern_157/diffuse.tga',)),
    (3172, 'shard-winter', 'Shard Winter', 'Shards',
     'Torn shards of pale grey, slate and teal, by Nobiax.',
     ('nobiax-31::pattern_154/diffuse.tga',)),
    (3173, 'shard-earth', 'Shard Earth', 'Shards',
     'Torn shards of brown, ochre and grey, by Nobiax.',
     ('nobiax-31::pattern_158/diffuse.tga',)),
    (3174, 'urban-blots', 'Urban Blots', 'Digital Blob',
     'Crisp stepped blobs of black, white and two greys, by 6666.',
     ('urban-blots',)),
    (3175, 'lime-spots', 'Lime Spots', 'Spot',
     'Olive and dark spots on a pale lime ground, by 6666.',
     ('lime-spots',)),
    (3176, 'blue-brush', 'Blue Brush', 'Brushstroke',
     'Sharp navy and ice-blue brush shapes, by cron.',
     ('blue-brush',)),
    (3177, 'woven-woodland', 'Woven Woodland', 'Woodland',
     'High-contrast green, black, brown and khaki woodland printed on a visible weave, by João Paulo.',
     ('woven-woodland',)),
    (3178, 'urban-knit', 'Urban Knit', 'Woodland',
     'Grey and black blobs on a coarse knit, by João Paulo.',
     ('urban-knit',)),
    (3179, 'star-forest', 'Star Forest', 'Star Fleck',
     'Green and olive flecks shaped like small stars, by Eugenio Hansen.',
     ('star-forest', 318, 1272, 576, 72)),
    (3180, 'star-ember', 'Star Ember', 'Star Fleck',
     'Orange and red flecks shaped like small stars, by Eugenio Hansen.',
     ('star-ember', 318, 1272, 576, 72)),
    (3181, 'marine-woodland', 'Marine Woodland', 'Woodland',
     'Teal, navy and white woodland blobs with soft shading, by Eugenio Hansen.',
     ('marine-woodland',)),
    (3182, 'urban-woodland', 'Urban Woodland', 'Woodland',
     'Grey, black and brick-red woodland blobs with soft shading, by Eugenio Hansen.',
     ('urban-woodland',)),
    (3183, 'hazard-pixel', 'Hazard Pixel', 'Digital',
     'Black, yellow and white recolour of the Russian EMR digital pattern, by Eugenio Hansen.',
     ('hazard-pixel',)),
    (3184, 'teal-pixel', 'Teal Pixel', 'Digital',
     'Turquoise and dark teal recolour of the Russian EMR digital pattern, by Eugenio Hansen.',
     ('teal-pixel',)),
]

# Rows of initial/catalog.tsv whose tile is a swatch made here (it replaced a study under the same item).
INITIAL = [
    (2812, 'mm-14', ('ivan-mm-14', 31, 11, 1100, 137)),
    # Ivan's six-colour desert in place of Dune Chip, initial_art.py's study of it, from 2026-12-10.
    (2806, 'dune-chip', ('ivan-dune-chip', 1491, 1, 990, 124)),
    # Stitched at the disc's own scale (512 px, one source pixel per texel of the game's 512 px texture)
    # from 192 px crops inside the disc (r 284 of its 304, inside the pale rim), none touching the three
    # small printed marks.
    (2813, 'mm-25', ('mm25', {'stitch': {'disc': (1464.5, 548.5, 284),
                                         'avoid': ((1428, 456, 1480, 490), (1320, 669, 1349, 693), (1644, 458, 1680, 498)),
                                         'side': 512, 'block': 192, 'overlap': 64, 'seed': 4}})),
]


def palette(image):
    quant = image.resize((128, 128), Image.Resampling.BOX).quantize(colors=5)
    colors = np.array(quant.getpalette(), dtype=np.uint8).reshape(-1, 3)
    return ' '.join('#' + bytes(colors[i]).hex().upper() for count, i in sorted(quant.getcolors(), reverse=True))


def origin(file):
    """The page a source is credited to, and the site's name."""
    if not file.startswith('https://'):
        return COMMONS + file, 'Wikimedia Commons'
    return file, {'opengameart.org': 'OpenGameArt', '3dtextures.me': '3dtextures.me',
                  'mod.gov.ua': 'Ministry of Defence of Ukraine',
                  'discord.com': 'Skhid Discord'}[file.split('/')[2]]


def draw(sources, out, table):
    out.mkdir(parents=True, exist_ok=True)
    rows = []
    for item, slug, name, family, description, how in table:
        image = cut(sources, how)
        file, _, _, licence, author = SWATCHES[how[0].partition('::')[0]][:5]
        url, site = origin(file)
        image.save(out / (slug + '.webp'), quality=94, method=4)
        rows.append((item, slug, name, family, description, url, f'{site} · {author} · {licence}', palette(image)))
        print(slug, flush=True)
    with (out / 'catalog.tsv').open('w', encoding='utf-8', newline='') as stream:
        writer = csv.writer(stream, delimiter='\t', lineterminator='\n')
        writer.writerow(('id', 'slug', 'name', 'family', 'description', 'source_url', 'source_label', 'palette'))
        writer.writerows(rows)


def build(sources, out, artists, initial):
    draw(sources, out, ROWS)
    draw(sources, artists, ARTIST_ROWS)
    for item, slug, how in INITIAL:
        image = cut(sources, how)
        image.save(initial / (slug + '.webp'), quality=94, method=4)
        print(f'{slug} (initial/, palette {palette(image)})', flush=True)


def fetch(target):
    target.mkdir(parents=True, exist_ok=True)
    for name, (_, url, digest, *_) in SWATCHES.items():
        path = target / name
        while not path.exists() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            if not url.startswith('https://'):
                path.write_bytes((HERE / url).read_bytes())
                if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
                    raise ValueError(f'{HERE / url}: not the expected file')
                continue
            request = urllib.request.Request(url, headers={'User-Agent': 'camo-atlas-fetch/1.0'})
            try:
                path.write_bytes(urllib.request.urlopen(request, timeout=300).read())
            except OSError as error:
                print(f'{name}: {error}; retrying in a minute', flush=True)
                time.sleep(60)
        print(name, digest, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest='command', required=True)
    get = commands.add_parser('fetch')
    get.add_argument('dir', type=Path)
    make = commands.add_parser('build')
    make.add_argument('--sources', required=True, type=Path)
    make.add_argument('--out', type=Path, default=HERE / 'classics')
    make.add_argument('--artists', type=Path, default=HERE / 'artists')
    make.add_argument('--initial', type=Path, default=HERE / 'initial')
    args = parser.parse_args()
    if args.command == 'fetch':
        fetch(args.dir)
    else:
        build(args.sources, args.out, args.artists, args.initial)


if __name__ == '__main__':
    main()
