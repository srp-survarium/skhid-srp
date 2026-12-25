package
{
   import flash.display.*;
   import flash.events.*;
   import flash.net.URLRequest;
   import flash.system.*;
   import flash.text.TextField;
   import flash.utils.getQualifiedClassName;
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
            function():void { icons.mission_pin(320,160,47,0); see("the pin at its place, with its metres","320 160 47 m"); trace("PIN SHOT"); pause(3000); },
            function():void { icons.mission_pin(100,200,9,0); see("the player has come nearer","100 200 9 m"); },
            function():void { icons.mission_pin(100,200,9,1); pause(600); },
            function():void { see("gone while he aims",""); icons.mission_pin(100,200,9,0); pause(700); },
            function():void { see("there again","100 200 9 m"); icons.mission_pin(); see("the pin is off the screen",""); },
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
            // A friend who waits (mission_waits): told before their icon is made, then over their head alone.
            function():void
            {
               icons.mission_waits(5);
               icons.create_player_icon(5,0,1);
               icons.set_player_icon_name(5,"Hawk");
               icons.set_player_icon_pos(5,200,300,1);
               icons.set_player_icon_visible(5,true);
               see_bars("two bars over a waiting friend's name","there");
            },
            function():void { icons.mission_waits(3); see_bars("they go from the first, to another","gone"); },
            function():void { icons.mission_waits(5); see_bars("and come back","there"); },
            function():void { icons.mission_waits(); see_bars("nobody waits","gone"); }];
         _icons.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,
            function(e:UncaughtErrorEvent):void { e.preventDefault(); _failures.push(String(e.error)); });
         _icons.load(new URLRequest("player_icons.swf"),new LoaderContext(false,new ApplicationDomain()));
         addChild(_icons);
         addEventListener(Event.ENTER_FRAME,this.tick);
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
               got = sign.getBounds(marker).bottom > marker.textField.y + 4 ? "over the name"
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
         var got:String = this.shown(this.icons.iconControl);
         trace("PIN " + (got == wanted ? "ok " + what : "FAIL " + what + ": \"" + got + "\", wanted \"" + wanted + "\""));
         if(got != wanted) _failures.push(what);
      }

      // "<x> <y> <its text>", "" while no pin shows.
      private function shown(parent:DisplayObjectContainer) : String
      {
         for(var i:int = 0; i < parent.numChildren; i++)
         {
            var child:DisplayObjectContainer = parent.getChildAt(i) as DisplayObjectContainer;
            if(child == null || !child.visible || child.alpha == 0) continue;
            if(getQualifiedClassName(child) == "survarium.controls::MissionMarker")
               return child.x + " " + child.y + " " + TextField(child.getChildAt(1)).text;
            var within:String = this.shown(child);
            if(within.length > 0) return within;
         }
         return "";
      }
   }
}
