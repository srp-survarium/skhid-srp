"""Use the 0.21 chat window for every channel, including private messages."""


def tab(original, live, art):
    # The original send button was hidden. Keep click-to-send and the friend's
    # online status in their own small areas, leaving the title free to grow.
    return [
        art(original['back']), art(original['head_mc']),
        art(original['text_inpput']), live['enterArrow'],
        art(original['text_chat']),
        *(art(original[f'dragger{i}']) for i in range(4)),
        art(original['labelTextField']), live['statusIndicator'],
        art(original['btn_close']), art(original['btn_hide']),
    ]
