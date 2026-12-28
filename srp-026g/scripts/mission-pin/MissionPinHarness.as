package
{
   import flash.display.*;
   import flash.events.*;
   import flash.net.URLRequest;
   import flash.system.*;
   import flash.text.TextField;
   import flash.utils.getQualifiedClassName;
   import flash.geom.Rectangle;
   import flash.utils.getTimer;

   // A mission's goal in the world (docs/notes/mission_panel.md) in the player icons movie's own root, told
   // as the game tells it. "PIN SHOT" for check.sh's picture; ends with "PIN RESULT pass" or
   // "PIN RESULT fail: ...".
   public class MissionPinHarness extends Sprite
   {
      private var _icons:Loader = new Loader();
      private var _failures:Array = [];
      private var _steps:Array;
      private var _until:int = 0;

      public function MissionPinHarness()
      {
         _steps = [
            function():void { icons.mission_pin_unit("m"); see("no pin before the first word",""); },
            function():void { icons.mission_pin(0,320,160,47,0); see("the goal's pin at its place, with its metres","320 160 47 m"); trace("PIN SHOT"); pause(3000); },
            function():void { icons.mission_pin(0,100,200,9,0); see("the player has come nearer","100 200 9 m"); },
            function():void { icons.mission_pin(0,100,200,9,1); pause(600); },
            function():void { see("gone while he aims",""); icons.mission_pin(0,100,200,9,0); pause(700); },
            function():void { see("there again","100 200 9 m"); icons.mission_pin(0); see("the pin is off the screen",""); },
            // Pins beside the goal's, with their labels; the goal's lies over them.
            function():void
            {
               icons.mission_pin_label(1,"Water tower");
               icons.mission_pin_label(8,"The drifter");
               icons.mission_pin(1,320,190,120,0);
               icons.mission_pin(8,130,90,35,0);
               icons.mission_pin(0,510,140,47,0);
               see("two more pins with what they are called","130 90 35 m The drifter, 320 190 120 m Water tower, 510 140 47 m");
               trace("PIN SHOT marks");
               pause(3000);
            },
            function():void
            {
               icons.mission_pin(8);
               icons.mission_pin_label(1,"Broken bridge");
               see("one goes, one is called anew","320 190 120 m Broken bridge, 510 140 47 m");
               icons.mission_pin(1);
               icons.mission_pin(0);
               see("all gone","");
            },
            // A fallen mate (mission_mate): told before his icon is made, then over his head.
            function():void
            {
               icons.mission_seconds_unit("s");
               icons.mission_mate(3,17000);
               icons.create_player_icon(3,0,1);
               icons.set_player_icon_name(3,"Rook");
               icons.set_player_icon_pos(3,500,300,1);
               icons.set_player_icon_visible(3,true);
               fallen("a fallen mate's name and seconds","Rook 17 s");
               as_large_as_the_name("the fallen tag");
               trace("PIN SHOT fallen");
               pause(3000);
            },
            function():void { icons.mission_mate(3,0); fallen("his seconds over, his name alone","Rook"); },
            function():void
            {
               icons.mission_mate(3,9000);
               icons.set_player_icon_name(3,"Wolfgang.Winterberg.WWW.Nord.Company");
               var name:String = over();
               if(name.length < 10 || name.substr(-4) != " 9 s" || name.indexOf("\u2026") < 0) _failures.push("a long name not cut: " + name);
            },
            function():void { icons.mission_mate(3,-1); fallen("up again",""); },
            // A mission's named friend (mission_friends): told before their icon is made, the panel's tag, and two
            // bars over it while they wait.
            function():void
            {
               icons.mission_friends(1 << 5,0,1 << 5,0,5);
               icons.create_player_icon(5,0,1);
               icons.set_player_icon_name(5,"Hawk");
               icons.set_player_icon_pos(5,200,300,1);
               icons.set_player_icon_visible(5,true);
               tag("a named friend's name in the panel's letters","Hawk ffffff");
               see_bars("two bars over a waiting friend's name","there");
            },
            function():void { icons.mission_friends(1 << 5,0,1 << 5,0); tag("they come: the tag stays","Hawk ffffff"); see_bars("and the bars go","gone"); },
            function():void { icons.mission_friends(1 << 5,0,1 << 5,0,5); see_bars("they wait again","there"); },
            function():void { icons.mission_mate(5,9000); tag("fallen: orange, with the seconds","Hawk 9 s ff9a3c"); },
            function():void { icons.mission_mate(5,-1); tag("up again: white","Hawk ffffff"); },
            function():void { icons.mission_friends(0,0,0,0); tag("no friend of a mission: the game's own tag",""); see_bars("and no bars","gone"); },
            // A mission's neutral is on another team: the game's enemy list has him, and he is marked all the same, in
            // light blue, his name as the game shows names.
            function():void
            {
               icons.mission_friends(0,1 << 5,0,0);
               icons.set_enemy_icon_ids([5]);
               icons.iconControl.set_player_icon_props({id:5,visible:true,rgb:0xff0000,name_visible:false});
               tag("a neutral's name in light blue","Hawk 9ccbf2");
               shown("an enemy's marker, were he one, stays off",true,false);
            },
            function():void { icons.set_player_name_visible(5,true); pause(1000); },
            function():void { shown("his name under the crosshair",true,true); trace("PIN SHOT neutral"); pause(3000); },
            function():void { icons.set_player_name_visible(5,false); pause(1000); },
            function():void { shown("and gone with the game's",true,false); },
            // A friend who is near is named while the player looks at him, one left behind all the time, another not.
            function():void
            {
               icons.iconControl.set_player_icon_props({id:5,visible:true,rgb:0xffffff,name_visible:false});
               icons.mission_friends(1 << 5,0,0,1 << 5,5);
               shown("a friend near by, not looked at: no name",true,false);
               see_bars("and no bars without it","gone");
               icons.set_player_name_visible(5,true);
               pause(1000);
            },
            function():void { shown("looked at: named",true,true); icons.mission_friends(1 << 5,0,0,0); shown("neither near nor left behind: no name",true,false); },
            function():void { icons.mission_friends(1 << 5,0,1 << 5,0); icons.set_player_name_visible(5,false); pause(1000); },
            function():void { shown("left behind: named though not looked at",true,true); },
            // The goal's distance and a friend's name at one place: both read, and keep off the hud's words.
            function():void
            {
               icons.mission_keep_clear(640,320,0,0,0,0);
               icons.mission_pin(0,200,262,47,0);
               pause(1000);
            },
            function():void { apart("the goal's metres and a name",null); trace("PIN SHOT apart"); pause(3000); },
            function():void
            {
               icons.mission_keep_clear(640,320,100,262,200,58);
               pause(1000);
            },
            function():void
            {
               apart("and off the hud's words: with no place near its arrow the name is not shown",
                  new Rectangle(100,262,200,58),true);
               icons.mission_keep_clear(640,320,0,0,0,0);
               pause(1000);
            },
            function():void { apart("the hud's words gone, the name is back",null); },
            function():void { icons.mission_keep_clear(0,0); },
            function():void { apart("no words of the world over the Tab sheet",null,true); icons.mission_keep_clear(640,320); pause(1000); },
            function():void { apart("and back with it closed",null); },
            function():void { new LayoutCheck(_icons.contentLoaderInfo.applicationDomain,layoutFails).run(); trace("PIN ok where the words go"); }];
         _icons.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,
            function(e:UncaughtErrorEvent):void { e.preventDefault(); _failures.push(String(e.error)); });
         _icons.load(new URLRequest("player_icons.swf"),new LoaderContext(false,new ApplicationDomain()));
         addChild(_icons);
         addEventListener(Event.ENTER_FRAME,this.tick);
      }

      private function layoutFails(what:String) : void
      {
         trace("PIN FAIL " + what);
         _failures.push(what);
      }

      // The goal's words and the name of the player at place 5 lie neither on one another nor on `kept`.
      private function apart(what:String, kept:Rectangle, gone:Boolean = false) : void
      {
         var control:* = this.icons.iconControl;
         var pin:* = null;
         var layer:DisplayObjectContainer = control.getChildAt(0);
         for(var i:int = 0; i < layer.numChildren; i++)
         {
            var child:* = layer.getChildAt(i);
            if(getQualifiedClassName(child) == "survarium.controls::MissionMarker" && child.visible) pin = child;
         }
         var marker:* = control.markersById[5];
         var name:Rectangle = null;
         for(i = 0; i < marker.numChildren; i++)
         {
            var tag:TextField = marker.getChildAt(i) as TextField;
            if(tag != null && tag != marker.textField && tag.visible) name = letters(tag,control);
         }
         var words:Rectangle = letters(TextField(pin.getChildAt(1)),control);
         // `gone`: the name is not drawn; with the sheet open (no box kept) neither are the metres
         var drawn:Boolean = false;
         for(i = 0; i < marker.numChildren; i++)
         {
            var shows:TextField = marker.getChildAt(i) as TextField;
            drawn = drawn || shows != null && shows.visible && shows.alpha > 0;
         }
         var good:Boolean = name != null && drawn != gone && (gone || !name.intersects(words))
            && (!gone || kept != null || !TextField(pin.getChildAt(1)).visible)
            && (kept == null || !words.intersects(kept));
         trace("PIN " + (good ? "ok " : "FAIL ") + what + " (name " + name + ", metres " + words + ")");
         if(!good) _failures.push(what);
      }

      // The box of a text's letters as they stand.
      private function letters(text:TextField, space:DisplayObject) : Rectangle
      {
         var box:Rectangle = text.getBounds(space);
         var scale:Number = box.width / text.width;
         box.inflate(-(box.width - text.textWidth * scale) / 2,-3 * scale);
         return box;
      }

      private function get icons() : *
      {
         return _icons.content;
      }

      private function pause(ms:int) : void
      {
         _until = getTimer() + ms;
      }

      private function tick(e:Event) : void
      {
         if(this.icons == null || this.icons.iconControl == null || getTimer() < _until) return;
         if(_steps.length == 0)
         {
            removeEventListener(Event.ENTER_FRAME,this.tick);
            trace("PIN RESULT " + (_failures.length == 0 ? "pass" : "fail: " + _failures.join("; ")));
            return;
         }
         try
         {
            _steps.shift()();
         }
         catch(error:Error)
         {
            _failures.push(error.getStackTrace());
         }
      }

      // Whether the marker of the player at place 5 is on, and whether the tag on it shows.
      private function shown(what:String, markerOn:Boolean, tagOn:Boolean) : void
      {
         var marker:* = this.icons.iconControl.markersById[5];
         var tagShows:Boolean = false;
         for(var i:int = 0; i < marker.numChildren; i++)
         {
            var text:TextField = marker.getChildAt(i) as TextField;
            if(text != null && text != marker.textField) tagShows = text.visible;
         }
         var good:Boolean = marker.visible == markerOn && tagShows == tagOn;
         trace("PIN " + (good ? "ok " : "FAIL ") + what);
         if(!good) _failures.push(what + ": marker " + marker.visible + ", tag " + tagShows);
      }

      // The tag of the player at place 5: its text and colour, "" while the game's own tag shows.
      private function tag(what:String, wanted:String) : void
      {
         var marker:* = this.icons.iconControl.markersById[5];
         var got:String = "";
         for(var i:int = 0; i < marker.numChildren; i++)
         {
            var text:TextField = marker.getChildAt(i) as TextField;
            if(text != null && text != marker.textField) got = text.text + " " + text.textColor.toString(16);
         }
         if(got == "" && marker.textField.alpha < 1) got = "no tag at all";
         trace("PIN " + (got == wanted ? "ok " + what : "FAIL " + what + ": \"" + got + "\", wanted \"" + wanted + "\""));
         if(got != wanted) _failures.push(what);
      }

      // The two bars over the head of the player at place 5: the one dark-edged sign of their marker.
      private function see_bars(what:String, wanted:String) : void
      {
         var marker:* = this.icons.iconControl.markersById[5];
         var size:Number = Number(marker.textField.defaultTextFormat.size);
         var got:String = "gone";
         for(var i:int = 0; i < marker.numChildren; i++)
         {
            var sign:Shape = marker.getChildAt(i) as Shape;
            if(sign != null && sign.visible && sign.filters.length == 2)
            {
               // over the name and no taller than its letters
               got = sign.getBounds(marker).bottom > marker.textField.y + 8 ? "over the name"
                  : sign.getBounds(marker).height > size ? "taller than the name" : "there";
            }
         }
         trace("PIN " + (got == wanted ? "ok " + what : "FAIL " + what + ": " + got + ", wanted " + wanted));
         if(got != wanted) _failures.push(what);
      }

      // The text over a fallen mate's head, "" for none.
      private function over() : String
      {
         var marker:* = this.icons.iconControl.markersById[3];
         for(var i:int = 0; i < marker.numChildren; i++)
         {
            var text:TextField = marker.getChildAt(i) as TextField;
            if(text != null && text != marker.textField) return text.text;
         }
         return "";
      }

      private function fallen(what:String, wanted:String) : void
      {
         var got:String = over();
         trace("PIN " + (got == wanted ? "ok " + what : "FAIL " + what + ": \"" + got + "\", wanted \"" + wanted + "\""));
         if(got != wanted) _failures.push(what);
      }

      // The fallen mate's letters are the name field's size, and so as large on the screen at every distance.
      private function as_large_as_the_name(what:String) : void
      {
         var marker:* = this.icons.iconControl.markersById[3];
         var got:Object = "none";
         for(var i:int = 0; i < marker.numChildren; i++)
         {
            var text:TextField = marker.getChildAt(i) as TextField;
            if(text != null && text != marker.textField) got = text.getTextFormat().size;
         }
         var wanted:Object = marker.textField.defaultTextFormat.size;
         trace("PIN " + (got == wanted ? "ok " + what + " is as large as the name" : "FAIL " + what + ": " + got + " points, the name " + wanted));
         if(got != wanted) _failures.push(what);
      }

      private function see(what:String, wanted:String) : void
      {
         var got:String = this.marks(this.icons.iconControl);
         trace("PIN " + (got == wanted ? "ok " + what : "FAIL " + what + ": \"" + got + "\", wanted \"" + wanted + "\""));
         if(got != wanted) _failures.push(what);
      }

      // Every pin that shows, from the lowest up: "<x> <y> <its metres>[ <its label>]", "" while none does.
      private function marks(parent:DisplayObjectContainer) : String
      {
         var found:Array = [];
         for(var i:int = 0; i < parent.numChildren; i++)
         {
            var child:DisplayObjectContainer = parent.getChildAt(i) as DisplayObjectContainer;
            if(child == null || !child.visible || child.alpha == 0) continue;
            if(getQualifiedClassName(child) == "survarium.controls::MissionMarker")
            {
               var label:String = TextField(child.getChildAt(2)).text;
               found.push(child.x + " " + child.y + " " + TextField(child.getChildAt(1)).text
                  + (label.length > 0 ? " " + label : ""));
               continue;
            }
            var within:String = this.marks(child);
            if(within.length > 0) found.push(within);
         }
         return found.join(", ");
      }
   }
}
