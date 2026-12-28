package survarium.mission
{
   import flash.geom.Point;
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.PixelSnapping;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.filters.DropShadowFilter;
   import flash.geom.ColorTransform;
   import flash.text.TextField;
   import flash.text.TextFormatAlign;
   import survarium.constants.Faction;
   import survarium.data.LocalizationData;
   import survarium.modes.WarFaction;

   // A talk as it stands low in the middle of the screen, on the soft dark ground of the goal and the
   // captions, as high as its words: who speaks, what he says, the brief's rows, the answers with one
   // marked, the keys. It is built from the foot up, anew at each change.
   // In a short scene (`sceneBar` says how high its bars are) the same sheet stands narrower at the left of the
   // picture between the bars, so that the man on the right stays free, and its keys stand in the lower bar.
   public class MissionTalkSheet extends Sprite
   {
      private static const WIDE:Number = 960;
      private static const FOOT:Number = 70;
      // In a short scene: where the sheet begins and how wide it is, of the screen's width, and how far its
      // foot stands over the lower bar. Its ground reaches so far past it to the left and to the man, and ends
      // this far over the bar.
      private static const SCENE_LEFT:Number = 0.07;
      private static const SCENE_WIDE:Number = 0.38;
      private static const SCENE_FOOT:Number = 110;
      private static const SCENE_GROUND_LEFT:Number = 200;
      private static const SCENE_GROUND_RIGHT:Number = 110;
      private static const SCENE_GROUND_CLEAR:Number = 8;

      private static const SMALL:Number = 20;
      private static const SMALL_COLOUR:uint = 0xB6BDBA;
      private static const KEY_GROUND:uint = 0x0A0E0E;
      private static const KEY_ALPHA:Number = 0.82;
      private static const KEY_HIGH:Number = 27;
      private static const KEY_SIDE:Number = 5;
      // Before a word, between a key and what stands after it, and between one pair and the next.
      private static const WORD_GAP:Number = 7;
      private static const KEY_GAP:Number = 14;
      private static const PAIR_GAP:Number = 20;
      // The game has number keys for so many rows; the rest are picked by the wheel or the arrows.
      private static const NUMBER_KEYS:int = 6;
      // The arrows' cap: two heads, so wide and high each, so far apart.
      private static const ARROW_WIDE:Number = 11;
      private static const ARROW_HIGH:Number = 9;
      private static const ARROW_BETWEEN:Number = 4;

      private static const ROW:Number = 46;
      // Over and under the letters of a row of more lines than one, and a line of names under an answer.
      private static const ROW_PADDING:Number = 6;
      private static const VOTER_LINE:Number = 26;
      private static const LABEL_SIZE:Number = 28;
      private static const LABEL_LEFT:Number = 40;
      private static const NUMBER_SIZE:Number = 24;
      private static const MARK:BitmapData = new MissionMark();
      // The answer that is not the server's stands so much lower, a thin rule in the gap.
      private static const APART_GAP:Number = 23;
      private static const APART_RULE:Number = 9;
      // Beside an answer, who picked it; the other answers fade when one has won.
      private static const VOTER_SIZE:Number = 21;
      private static const VOTER_GAP:Number = 14;
      private static const VOTER_BETWEEN:Number = 10;
      private static const LOST_ALPHA:Number = 0.4;
      // A vote's bar, so far over the answers: what is left of it white over the rest.
      private static const BAR_OVER:Number = 16;
      private static const BAR_HIGH:Number = 3;
      private static const BAR_REST_ALPHA:Number = 0.18;
      // What the foot's line keeps clear of the keys.
      private static const FOOT_KEYS_GAP:Number = 30;
      // The mark fades in far left of the words' column.
      private static const MARK_LEFT:Number = -170;
      private static const MARK_ABOVE:Number = 9;

      private static const BRIEF_SIZE:Number = 26;
      private static const BRIEF_WORD_SIZE:Number = 22;
      // The grey word stands so much lower, on the line of the larger letters beside it.
      private static const BRIEF_WORD_LOWER:Number = 5;
      private static const BRIEF_GAP:Number = 34;
      private static const BRIEF_ROW:Number = 38;
      private static const BRIEF_ABOVE:Number = 28;
      private static const BRIEF_BELOW:Number = 47;

      private static const WORDS_SIZE:Number = 32;
      private static const QUESTION_SIZE:Number = 23;

      private static const HEAD:Number = 46;
      private static const EMBLEM:Number = 44;
      private static const NAME_SIZE:Number = 33;
      private static const FACTION_SIZE:Number = 21;
      private static const PAGES_SIZE:Number = 24;
      private static const PAGES_COLOUR:uint = 0xA4AAA8;

      // So far the ground reaches past the words on both sides, over the head's row and under the screen:
      // its soft edges lie there.
      private static const GROUND_SIDE:Number = 250;
      private static const GROUND_ABOVE:Number = 52;
      private static const GROUND_BELOW:Number = 60;
      // What stands over a talk begins so far above its head's row.
      private static const ABOVE:Number = 36;

      private var _letters:MissionLetters;
      private var _ground:MissionShade = new MissionShade();
      private var _screenWidth:Number = 0;
      private var _screenHeight:Number = 0;
      private var _left:Number = 0;
      private var _wide:Number = WIDE;
      // The height of the short scene's bars; NaN: the sheet stands over the match.
      private var _sceneBar:Number = NaN;
      private var _high:Number = 0;
      // The vote's bar, while one stands.
      private var _bar:Shape = null;
      private var _vote:MissionVote = null;
      // Where the key hints in a scene's lower bar end; 0 while none stand there.
      private var _keysRight:Number = 0;
      private var _players:Function;
      private var _lensOf:Function;

      // `nameOf`: a player's name by his place.
      // `lensOf`: the brief's small map over a place.
      public function MissionTalkSheet(letters:MissionLetters, nameOf:Function, lensOf:Function)
      {
         _letters = letters;
         _players = nameOf;
         _lensOf = lensOf;
         visible = false;
      }

      public function place(screenWidth:Number, screenHeight:Number) : void
      {
         _screenWidth = screenWidth;
         _screenHeight = screenHeight;
         measure();
      }

      public function set sceneBar(high:Number) : void
      {
         _sceneBar = high;
         measure();
      }

      private function get inScene() : Boolean
      {
         return !isNaN(_sceneBar);
      }

      private function measure() : void
      {
         _wide = inScene ? Math.round(_screenWidth * SCENE_WIDE) : WIDE;
         _left = inScene ? Math.round(_screenWidth * SCENE_LEFT) : (_screenWidth - WIDE) / 2;
      }

      // From the screen's foot to where what stands over the talk begins; 0 while it does not show.
      public function get high() : Number
      {
         return visible ? _high : 0;
      }

      public function get wordsLeft() : Number
      {
         return _left;
      }

      public function get keysRight() : Number
      {
         return _keysRight;
      }

      // Null: no talk is open.
      public function show(talk:MissionTalk) : void
      {
         while(numChildren > 0)
         {
            removeChildAt(0);
         }
         _bar = null;
         _vote = null;
         _keysRight = 0;
         // A short scene's list of questions has rows and no words.
         visible = talk != null && (talk.words.text.length > 0 || talk.answers.length > 0);
         if(!visible)
         {
            return;
         }
         _vote = talk.vote;
         var top:Number = inScene ? _screenHeight - _sceneBar - SCENE_FOOT : _screenHeight - FOOT;
         // Where the vote's words at the foot end: before the keys, which in a scene are not beside them.
         var footRight:Number = _left + _wide;
         if(inScene)
         {
            addKeysInBar(talk);
         }
         else
         {
            footRight = addKeys(talk,footRight,top,KEY_GROUND,KEY_ALPHA) - FOOT_KEYS_GAP;
         }
         if(_vote != null && _vote.foot.length > 0)
         {
            top = addFoot(_vote.foot,footRight,top);
         }
         top = addAnswers(talk.answers,talk.mark,top - 8);
         top = addBrief(talk.briefRows,talk.lens,top);
         // in a scene his words are its caption (MissionScene.asks)
         top = addWords(inScene ? MissionWords.NONE : talk.words,top) - HEAD;
         addHead(talk,top);
         _high = _screenHeight - top + ABOVE;
         coverGround(top);
         addChildAt(_ground,0);
      }

      // Under all of the sheet from `top` down; in a scene it ends before the lower bar and before the man.
      private function coverGround(top:Number) : void
      {
         var from:Number = top - GROUND_ABOVE;
         if(inScene)
         {
            var end:Number = _screenHeight - _sceneBar - SCENE_GROUND_CLEAR;
            _ground.cover(_left - SCENE_GROUND_LEFT,from,_wide + SCENE_GROUND_LEFT + SCENE_GROUND_RIGHT,end - from);
         }
         else
         {
            _ground.cover(_left - GROUND_SIDE,from,_wide + 2 * GROUND_SIDE,_screenHeight + GROUND_BELOW - from);
         }
      }

      // The keys in the middle of the lower bar, from the answers' left edge, as high as the scene's line to skip.
      private function addKeysInBar(talk:MissionTalk) : void
      {
         var first:int = numChildren;
         var top:Number = Math.round(_screenHeight - _sceneBar / 2) - MissionSkip.TOP - 1;
         var start:Number = addKeys(talk,0,top,MissionSkip.KEY_GROUND,1);
         move(first,_left + LABEL_LEFT - start,0);
         _keysRight = numChildren > first ? _left + LABEL_LEFT - start : 0;
      }

      // All that was added from the child at `first` on.
      private function move(first:int, x:Number, y:Number) : void
      {
         for(var i:int = first; i < numChildren; i++)
         {
            getChildAt(i).x += Math.round(x);
            getChildAt(i).y += Math.round(y);
         }
      }

      // The bar at `now`; false once it runs down no more.
      public function tick(now:int) : Boolean
      {
         if(_bar == null)
         {
            return false;
         }
         _bar.graphics.clear();
         _bar.graphics.beginFill(MissionLetters.WHITE,BAR_REST_ALPHA);
         _bar.graphics.drawRect(0,0,_wide,BAR_HIGH - 1);
         _bar.graphics.endFill();
         _bar.graphics.beginFill(MissionLetters.WHITE);
         _bar.graphics.drawRect(0,0,_wide * _vote.part(now),BAR_HIGH);
         _bar.graphics.endFill();
         return _vote.runs(now);
      }

      // The vote's line at the foot's left, its last row on the keys' one; where its top is.
      private function addFoot(text:String, right:Number, top:Number) : Number
      {
         var field:TextField = _letters.field(SMALL,SMALL_COLOUR,TextFormatAlign.LEFT);
         field.text = "A";
         var row:Number = field.height;
         MissionLetters.fill(field,text,right - _left);
         field.x = Math.round(_left);
         field.y = Math.round(top + 1 - (field.height - row));
         addChild(field);
         return field.y - 1;
      }

      // From `right` leftwards: each key on its dark ground before the word for what it does. Where they begin.
      private function addKeys(talk:MissionTalk, right:Number, top:Number, ground:uint, alpha:Number) : Number
      {
         var count:int = talk.answers.length;
         if(talk.words.isLast && count == 0)
         {
            return right;
         }
         if(count > 1)
         {
            right = addWord("st_srp_hud_talk_move",right,top);
            right = addKey(LocalizationData.getName("st_srp_hud_talk_wheel"),right,top,ground,alpha);
            right = addArrows(right,top,ground,alpha);
            right = addKey("1-" + Math.min(count,NUMBER_KEYS),right,top,ground,alpha) - PAIR_GAP;
         }
         right = addWord(talk.words.isLast ? "st_srp_hud_talk_choose" : "st_srp_hud_talk_next",right,top);
         right = addKey(LocalizationData.getName("st_srp_hud_talk_use"),right,top,ground,alpha);
         // Enter takes an answer and never goes on to his next words
         if(talk.words.isLast)
         {
            right = addKey("Enter",right,top,ground,alpha);
         }
         return right + KEY_GAP;
      }

      // The arrows up and down on one cap, drawn: not every font has their letters.
      private function addArrows(right:Number, top:Number, ground:uint, alpha:Number) : Number
      {
         var wide:Number = 2 * ARROW_WIDE + ARROW_BETWEEN;
         var x:Number = Math.round(right - wide - WORD_GAP);
         bar(x - KEY_SIDE,top + 2,wide + 2 * KEY_SIDE,KEY_HIGH,ground,alpha);
         var heads:Shape = new Shape();
         var foot:Number = (KEY_HIGH + ARROW_HIGH) / 2;
         var head:Number = foot - ARROW_HIGH;
         var down:Number = ARROW_WIDE + ARROW_BETWEEN;
         heads.graphics.beginFill(MissionLetters.WHITE);
         heads.graphics.moveTo(0,foot);
         heads.graphics.lineTo(ARROW_WIDE / 2,head);
         heads.graphics.lineTo(ARROW_WIDE,foot);
         heads.graphics.lineTo(0,foot);
         heads.graphics.moveTo(down,head);
         heads.graphics.lineTo(down + ARROW_WIDE,head);
         heads.graphics.lineTo(down + ARROW_WIDE / 2,foot);
         heads.graphics.lineTo(down,head);
         heads.graphics.endFill();
         heads.x = x;
         heads.y = Math.round(top + 2);
         addChild(heads);
         return right - wide - WORD_GAP - KEY_GAP;
      }

      // Both give back where the next one, left of it, ends.
      private function addWord(key:String, right:Number, top:Number) : Number
      {
         var word:TextField = add(LocalizationData.getName(key),SMALL,SMALL_COLOUR,0,top + 1);
         word.x = Math.round(right - word.width);
         return right - word.width - WORD_GAP;
      }

      private function addKey(name:String, right:Number, top:Number, ground:uint, alpha:Number) : Number
      {
         var key:TextField = _letters.field(SMALL,MissionLetters.WHITE);
         key.text = name;
         key.x = Math.round(right - key.width - WORD_GAP);
         key.y = Math.round(top + 1);
         bar(key.x - KEY_SIDE,top + 2,key.width + 2 * KEY_SIDE,KEY_HIGH,ground,alpha);
         addChild(key);
         return right - key.width - WORD_GAP - KEY_GAP;
      }

      private function addAnswers(answers:Array, mark:int, foot:Number) : Number
      {
         if(answers.length == 0)
         {
            return foot;
         }
         // From the last row up: a row is as high as its words.
         var top:Number = foot;
         for(var i:int = answers.length - 1; i >= 0; i--)
         {
            var first:int = numChildren;
            var high:Number = addAnswer(answers[i],i + 1,i == mark);
            if(_vote != null && _vote.winner > 0 && _vote.winner != i + 1)
            {
               fade(first);
            }
            top -= high;
            move(first,0,top);
            if(answers[i].apart)
            {
               top -= APART_GAP;
               bar(_left,top + APART_RULE,_wide,1,MissionLetters.WHITE,BAR_REST_ALPHA);
            }
         }
         if(_vote != null && !isNaN(_vote.part(0)))
         {
            _bar = new Shape();
            _bar.x = Math.round(_left);
            _bar.y = Math.round(top - BAR_OVER);
            addChild(_bar);
            tick(MissionNow.ms());
         }
         return top - 12;
      }

      // All that was added from the child at `first` on.
      private function fade(first:int) : void
      {
         for(var i:int = first; i < numChildren; i++)
         {
            getChildAt(i).alpha = LOST_ALPHA;
         }
      }

      // A row with its top at 0; how high it is.
      private function addAnswer(answer:MissionAnswer, number:int, marked:Boolean) : Number
      {
         var colour:uint = answer.colour(marked);
         var first:int = numChildren;
         add(String(number),NUMBER_SIZE,answer.goes ? colour : marked ? MissionLetters.WHITE : MissionLetters.GREY,_left,6);
         var label:TextField = add(answer.label,LABEL_SIZE,colour,_left + LABEL_LEFT,0,_wide - LABEL_LEFT);
         var high:Number = label.height > ROW ? label.height + ROW_PADDING : ROW;
         label.y = Math.round((high - label.height) / 2);
         if(_vote != null)
         {
            high += addVoters(_vote.picked(number),label,high);
         }
         if(marked)
         {
            addChildAt(markFor(colour,high),first);
         }
         return high;
      }

      // Who picked an answer, beside it, or under it where there is no room beside it: a mate in the squad's
      // green, the player himself in white. How much higher that makes the row.
      private function addVoters(voters:Array, label:TextField, high:Number) : Number
      {
         var first:int = numChildren;
         var x:Number = label.x + label.width + VOTER_GAP;
         for each(var voter:MissionVoter in voters)
         {
            var name:TextField = add(_players(voter.place),VOTER_SIZE,voter.isSelf ? MissionLetters.WHITE : MissionLetters.MATE,x,label.y + 8);
            x += name.width + VOTER_BETWEEN;
         }
         if(x - VOTER_BETWEEN <= _left + _wide || numChildren == first)
         {
            return 0;
         }
         move(first,label.x - getChildAt(first).x,high - 2 - getChildAt(first).y);
         return VOTER_LINE;
      }

      private function markFor(colour:uint, high:Number) : Bitmap
      {
         var mark:Bitmap = new Bitmap(MARK,PixelSnapping.NEVER,true);
         var part:Number = _wide / WIDE;
         mark.scaleX = part;
         mark.height = MARK.height + high - ROW;
         mark.x = _left + MARK_LEFT * part;
         mark.y = -MARK_ABOVE;
         mark.transform.colorTransform = new ColorTransform(0,0,0,1,colour >> 16,colour >> 8 & 0xFF,colour & 0xFF,0);
         return mark;
      }

      private function addBrief(rows:Array, place:Point, foot:Number) : Number
      {
         if(rows.length == 0)
         {
            return foot;
         }
         var top:Number = foot - BRIEF_BELOW - rows.length * BRIEF_ROW;
         var widest:Number = 0;
         for(var i:int = 0; i < rows.length; i++)
         {
            var word:TextField = add(rows[i].word,BRIEF_WORD_SIZE,MissionLetters.GREY,_left,top + i * BRIEF_ROW + BRIEF_WORD_LOWER);
            widest = Math.max(widest,word.width);
         }
         for(i = 0; i < rows.length; i++)
         {
            add(rows[i].text,BRIEF_SIZE,MissionLetters.WHITE,_left + widest + BRIEF_GAP,top + i * BRIEF_ROW);
         }
         if(place != null)
         {
            addLens(place,top + rows.length * BRIEF_ROW / 2);
         }
         return top - BRIEF_ABOVE;
      }

      // At the right of the brief's rows, in their middle.
      private function addLens(place:Point, middle:Number) : void
      {
         var lens:MissionLens = _lensOf(place);
         if(lens == null)
         {
            return;
         }
         lens.x = _left + _wide - MissionLens.RADIUS;
         lens.y = Math.round(middle);
         addChild(lens);
      }

      private function addWords(words:MissionWords, foot:Number) : Number
      {
         if(words.text.length == 0)
         {
            // with no words between them a vote's bar keeps its room under the head
            return _bar == null ? foot : foot - BAR_OVER;
         }
         var text:TextField = add(words.text,WORDS_SIZE,MissionLetters.WHITE,_left,0);
         text.y = Math.round(foot - text.height);
         if(words.question.length == 0)
         {
            return foot - text.height;
         }
         var question:TextField = add(words.question,QUESTION_SIZE,MissionLetters.GREY,_left,0);
         var top:Number = foot - text.height - question.height + 2;
         question.y = Math.round(top);
         return top;
      }

      private function addHead(talk:MissionTalk, top:Number) : void
      {
         var faction:int = WarFaction.ofEmblem(talk.emblem);
         var nameLeft:Number = _left;
         if(faction != Faction.NONE)
         {
            var emblem:Bitmap = new Bitmap(WarFaction.emblem(faction),PixelSnapping.AUTO,true);
            emblem.scaleX = emblem.scaleY = EMBLEM / emblem.height;
            emblem.x = _left;
            emblem.y = Math.round(top);
            emblem.filters = [new DropShadowFilter(2,90,0,0.7,4,4,1)];
            addChild(emblem);
            nameLeft += emblem.width + 11;
         }
         var name:TextField = add(talk.name,NAME_SIZE,MissionLetters.WHITE,nameLeft,top - 1);
         if(faction != Faction.NONE)
         {
            add(WarFaction.name(faction),FACTION_SIZE,SMALL_COLOUR,name.x + name.width + 9,top + 11);
         }
         if(talk.words.pages > 1)
         {
            addPages(talk.words,top);
         }
      }

      // "1/3" at the right end, as the ammunition is counted.
      private function addPages(words:MissionWords, top:Number) : void
      {
         var all:TextField = add("/" + words.pages,PAGES_SIZE,PAGES_COLOUR,0,top + 8);
         var page:TextField = add(String(words.page),WORDS_SIZE,MissionLetters.WHITE,0,top);
         all.x = Math.round(_left + _wide - all.width);
         page.x = Math.round(all.x - page.width + 3);
      }

      // A text from `x` on, in several lines where it is wider than `most`, or than the sheet.
      private function add(text:String, size:Number, colour:uint, x:Number, y:Number, most:Number = NaN) : TextField
      {
         var field:TextField = _letters.field(size,colour,TextFormatAlign.LEFT);
         MissionLetters.fill(field,text,isNaN(most) ? _wide : most);
         field.x = Math.round(x);
         field.y = Math.round(y);
         addChild(field);
         return field;
      }

      private function bar(x:Number, y:Number, wide:Number, high:Number, colour:uint, alpha:Number) : void
      {
         var shape:Shape = new Shape();
         shape.graphics.beginFill(colour,alpha);
         shape.graphics.drawRect(Math.round(x),Math.round(y),Math.round(wide),high);
         shape.graphics.endFill();
         addChild(shape);
      }
   }
}
