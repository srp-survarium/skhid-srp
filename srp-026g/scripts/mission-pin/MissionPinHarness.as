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
            function():void { see("there again","100 200 9 m"); icons.mission_pin(); see("the pin is off the screen",""); }];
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
