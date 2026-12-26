package survarium.mission
{
   import flash.display.Graphics;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.text.TextField;

   // A short scene on the player's screen (docs/notes/mission_panel.md): the black between two shots, two
   // bars, the caption in the lower one and the line to skip at its right end. The game says whether the
   // players are held and how black it is (show); the server's X lines say that this is a scene, and who
   // wants to skip it. A hold without them (the squad's restart) is black alone.
   public class MissionScene extends Sprite
   {
      // Each bar, of the screen's height.
      private static const BAR:Number = 0.14;
      // Who has asked, or who is awaited, in the upper bar.
      private static const ASKED_SIZE:Number = 24;
      // Its words keep this far from the screen's sides.
      private static const ASKED_SIDE:Number = 80;
      // A question's caption stays until the talk under it says otherwise.
      private static const UNTIL_ANSWERED:int = 24 * 60 * 60 * 1000;

      private var _black:Shape = new Shape();
      // The bars and what stands in them.
      private var _framed:Sprite = new Sprite();
      private var _bars:Shape = new Shape();
      private var _caption:MissionCaption;
      private var _skip:MissionSkip;
      private var _asked:TextField;
      private var _askedText:String = "";
      // The question that stands as the caption; "" while the caption is no question.
      private var _question:String = "";
      // The list of the questions that the scene's players ask, over the bars.
      private var _list:Sprite = new Sprite();
      private var _on:Boolean = false;
      private var _screenWidth:Number = 0;
      private var _screenHeight:Number = 0;

      // `skip`: what a held key tells.
      public function MissionScene(letters:MissionLetters, skip:Function)
      {
         mouseEnabled = mouseChildren = false;
         _caption = new MissionCaption(letters,true);
         _skip = new MissionSkip(letters,skip);
         _black.alpha = 0;
         _framed.visible = false;
         _framed.addChild(_bars);
         _framed.addChild(_caption);
         _asked = letters.field(ASKED_SIZE,MissionLetters.WHITE);
         _framed.addChild(_skip);
         _framed.addChild(_asked);
         addChild(_black);
         addChild(_framed);
         addChild(_list);
         visible = false;
      }

      // Whether the match's own things are away.
      public function get on() : Boolean
      {
         return _on;
      }

      // How high each of the two bars is.
      public function get barHigh() : Number
      {
         return Math.round(_screenHeight * BAR);
      }

      // Shows the sheet of an open talk in this scene: the use key then picks in it and skips nothing.
      public function takeTalk(sheet:Sprite) : void
      {
         _list.addChild(sheet);
      }

      // While a talk is open in the scene, its sheet has the lower bar.
      public function set talkOpen(open:Boolean) : void
      {
         // once, as it opens: a caption from before is no part of it, one that comes under it stays
         if(open && _skip.visible)
         {
            _skip.release();
            hush();
         }
         _skip.visible = !open;
      }

      // The words that the speaker of the open talk puts to all, "" for none: his caption, as every line of a
      // scene, until the talk ends or another line is said.
      public function asks(name:String, words:String, now:int) : void
      {
         if(words == _question)
         {
            return;
         }
         if(words.length > 0)
         {
            _caption.say(name,MissionSpeaker.NEAR,words,UNTIL_ANSWERED,now);
         }
         else
         {
            _caption.clear();
         }
         _question = words;
      }

      private function hush() : void
      {
         _caption.clear();
         _question = "";
      }

      // Who asked what, or who is awaited; "" for neither.
      public function set asked(text:String) : void
      {
         _askedText = text;
         layAsked();
      }

      // `black`: 0 to 1.
      public function show(on:Boolean, black:Number) : void
      {
         _on = on;
         visible = on;
         _black.alpha = Math.max(0,Math.min(1,black));
         frame();
      }

      public function skippable(wanted:int, of:int, mine:Boolean) : void
      {
         _skip.tell(wanted,of,mine);
         frame();
      }

      // There is nothing to skip any more; the bars stay until the game has given the picture back.
      public function notSkippable() : void
      {
         _skip.withdraw();
      }

      public function say(name:String, way:String, words:String, ms:int, now:int) : void
      {
         _caption.say(name,way,words,ms,now);
         _question = "";
      }

      public function press(now:int) : void
      {
         if(_on)
         {
            _skip.press(now);
         }
      }

      public function release() : void
      {
         _skip.release();
      }

      // The frame at `now`; false once nothing in it runs.
      public function draw(now:int) : Boolean
      {
         var caption:Boolean = _caption.draw(now);
         var skip:Boolean = _skip.draw(now);
         return caption || skip;
      }

      // The texts were handed again.
      public function textsChanged() : void
      {
         _skip.lay();
      }

      public function place(screenWidth:Number, screenHeight:Number) : void
      {
         _screenWidth = screenWidth;
         _screenHeight = screenHeight;
         var high:Number = this.barHigh;
         fill(_black.graphics,0,screenHeight);
         fill(_bars.graphics,0,high);
         _bars.graphics.beginFill(0);
         _bars.graphics.drawRect(0,screenHeight - high,screenWidth,high);
         _bars.graphics.endFill();
         _caption.bar = high;
         _caption.place(screenWidth,screenHeight);
         _skip.place(screenWidth,screenHeight - high / 2);
         layAsked();
      }

      private function layAsked() : void
      {
         MissionLetters.fill(_asked,_askedText,Math.max(1,_screenWidth - 2 * ASKED_SIDE));
         _asked.x = Math.round((_screenWidth - _asked.width) / 2);
         _asked.y = Math.round((_screenHeight * BAR - _asked.height) / 2);
      }

      // A new match.
      public function clear() : void
      {
         hush();
         _skip.withdraw();
         this.asked = "";
         this.talkOpen = false;
         show(false,0);
      }

      private function fill(into:Graphics, top:Number, high:Number) : void
      {
         into.clear();
         into.beginFill(0);
         into.drawRect(0,top,_screenWidth,high);
         into.endFill();
      }

      // The bars come with a scene and go with its last black.
      private function frame() : void
      {
         if(!_on)
         {
            _framed.visible = false;
         }
         else if(_skip.offered)
         {
            _framed.visible = true;
         }
      }
   }
}
