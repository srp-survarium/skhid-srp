package
{
   import flash.display.*;
   import flash.events.*;
   import flash.geom.*;
   import flash.net.URLRequest;
   import flash.system.*;

   // The arrow over a player's head, ours (player_icons.swf) beside the stock movie's (stock.swf): the
   // arrow takes its colour and the dark shadow under it keeps its own. Each case's two pictures of the
   // marker's icon must be the same pixel for pixel: a team's colour beside the stock movie given that
   // colour; a colour only the movie gives (frozen, a mission's tags) beside the stock movie given it as
   // a teammate's.
   // "ARROWS SHOT" for check.sh's screenshot (stock left, ours right, enlarged); ends with
   // "ARROWS RESULT pass" or "... fail: ...".
   public class ArrowShadowHarness extends Sprite
   {
      private static const PLACE:uint = 3;
      private static const ENLARGED:int = 3;
      private static const SIDE:int = 32;
      private static const WHITE:uint = 0xFFFFFF;
      private static const SQUAD:uint = 0x00FF00;
      private static const OTHER:uint = 0xF2C200;
      // The frames' arrows: a triangle, a diamond, a square (icon types).
      private static const SHAPES:Array = [1,5,9];
      private var ours:Loader = new Loader();
      private var stock:Loader = new Loader();
      private var failures:Array = [];
      private var cases:int = 0;
      private var done:Boolean = false;

      public function ArrowShadowHarness()
      {
         stage.scaleMode = StageScaleMode.NO_SCALE;
         stage.align = StageAlign.TOP_LEFT;
         load(ours,"player_icons.swf");
         load(stock,"stock.swf");
         addEventListener(Event.ENTER_FRAME,tick);
      }

      private function load(loader:Loader, url:String) : void
      {
         loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,
            function(e:UncaughtErrorEvent):void { e.preventDefault(); failures.push(String(e.error)); });
         loader.load(new URLRequest(url),new LoaderContext(false,new ApplicationDomain()));
      }

      // A new marker of a player at PLACE, its arrow's type set.
      private function marker(movie:*, type:uint) : *
      {
         movie.create_player_icon(PLACE,0,1);
         movie.set_player_icon_type(PLACE,type);
         return movie.iconControl.getChildAt(movie.iconControl.numChildren - 1);
      }

      private function colour(movie:*, rgb:uint, alpha:uint = 255) : void
      {
         movie.set_player_color(PLACE,rgb >> 16,rgb >> 8 & 0xFF,rgb & 0xFF,alpha);
      }

      private function picture(icon:DisplayObject) : BitmapData
      {
         var bitmap:BitmapData = new BitmapData(SIDE,SIDE,true,0);
         var box:Rectangle = icon.getBounds(icon);
         bitmap.draw(icon,new Matrix(1,0,0,1,Math.round(SIDE / 2 - box.x - box.width / 2),
            Math.round(SIDE / 2 - box.y - box.height / 2)));
         return bitmap;
      }

      // Whether the whole picture is in the bitmap: nothing on its border.
      private function whole(bitmap:BitmapData) : Boolean
      {
         var drawn:Rectangle = bitmap.getColorBoundsRect(0xFF000000,0,false);
         return drawn.left > 0 && drawn.top > 0 && drawn.right < SIDE && drawn.bottom < SIDE;
      }

      // The strongest dark and the strongest light pixel: the shadow's and the arrow's.
      private function ends(bitmap:BitmapData) : Object
      {
         var found:Object = {dark:0,light:0};
         for(var y:int = 0; y < SIDE; y++)
         {
            for(var x:int = 0; x < SIDE; x++)
            {
               var pixel:uint = bitmap.getPixel32(x,y);
               var bright:uint = Math.max(pixel >> 16 & 0xFF,pixel >> 8 & 0xFF,pixel & 0xFF);
               var end:String = bright < 0x40 ? "dark" : "light";
               if(pixel >>> 24 > uint(found[end]) >>> 24) found[end] = pixel;
            }
         }
         return found;
      }

      private function hex(value:uint) : String
      {
         return "0x" + (value + 0x100000000).toString(16).substr(1).toUpperCase();
      }

      private function show(bitmap:BitmapData, column:int, row:int) : void
      {
         var shown:Bitmap = new Bitmap(bitmap);
         shown.scaleX = shown.scaleY = ENLARGED;
         shown.x = column * SIDE * ENLARGED;
         shown.y = row * SIDE * ENLARGED;
         addChild(shown);
      }

      // `given` sets our marker up; `rgb` and `alpha`: what the stock movie's is given.
      private function compare(name:String, rgb:uint, given:Function, alpha:uint = 255) : void
      {
         for(var shape:int = 0; shape < SHAPES.length; shape++)
         {
            var type:uint = SHAPES[shape];
            var theirs:* = Object(stock.content);
            var movie:* = Object(ours.content);
            var expected:* = marker(theirs,type);
            colour(theirs,rgb,alpha);
            var actual:* = marker(movie,type);
            given(movie,type);
            var want:BitmapData = picture(expected.icon);
            var got:BitmapData = picture(actual.icon);
            reset(movie);
            var w:Object = ends(want), g:Object = ends(got);
            var ok:Boolean = w.dark != 0 && w.light != 0 && whole(want) && want.compare(got) === 0;
            var line:String = name + " type " + type + ": shadow " + hex(g.dark) + " (stock " + hex(w.dark) +
               "), arrow " + hex(g.light) + " (stock " + hex(w.light) + ")";
            trace("ARROWS " + (ok ? "ok " : "FAIL ") + line);
            if(!ok) failures.push(line);
            var column:int = int(cases / 12) * 2;
            show(want,column,cases % 12);
            show(got,column + 1,cases % 12);
            cases++;
         }
      }

      // What a case told our movie as a whole, taken back.
      private function reset(movie:*) : void
      {
         movie.freeze_tag_markers(0);
         movie.mission_friends(0,0,0,0,-1);
         movie.mission_mate(PLACE,-1);
         movie.set_enemy_icon_ids([]);
      }

      private function team(rgb:uint, alpha:uint = 255, enemy:Boolean = false) : Function
      {
         var self:ArrowShadowHarness = this;
         return function(movie:*, type:uint):void {
            if(enemy) movie.set_enemy_icon_ids([PLACE]);
            self.colour(movie,rgb,alpha);
         };
      }

      private function frozen(rgb:uint, enemy:Boolean = false) : Function
      {
         var colouring:Function = team(rgb,255,enemy);
         return function(movie:*, type:uint):void {
            colouring(movie,type);
            movie.freeze_tag_markers(1 << PLACE);
         };
      }

      private function tick(e:Event) : void
      {
         if(done || ours.content == null || stock.content == null ||
            Object(ours.content).iconControl == null || Object(stock.content).iconControl == null) return;
         done = true;
         try
         {
            var ice:uint = (ours.contentLoaderInfo.applicationDomain
               .getDefinition("survarium.controls.HUDMarker") as Class).FROZEN_COLOR;
            compare("teammate",WHITE,team(WHITE));
            compare("squad mate",SQUAD,team(SQUAD));
            compare("another colour",OTHER,team(OTHER));
            // an enemy's arrow is the game's red whatever colour is sent
            compare("enemy",0xFF0000,team(WHITE,255,true));
            compare("faded teammate",WHITE,team(WHITE,128),128);
            compare("frozen teammate",ice,frozen(WHITE));
            compare("frozen enemy",ice,frozen(WHITE,true));
            compare("thawed squad mate",SQUAD,function(movie:*, type:uint):void {
               frozen(SQUAD)(movie,type);
               movie.freeze_tag_markers(0);
            });
            compare("frozen, then another arrow",ice,function(movie:*, type:uint):void {
               frozen(WHITE)(movie,type == 1 ? 5 : 1);
               movie.set_player_icon_type(PLACE,type);
            });
            compare("mission's friend",WHITE,function(movie:*, type:uint):void {
               movie.mission_friends(1 << PLACE,0,0,0,-1);
            });
            compare("mission's neutral",0x9CCBF2,function(movie:*, type:uint):void {
               movie.mission_friends(0,1 << PLACE,0,0,-1);
            });
            compare("fallen mate",0xFF9A3C,function(movie:*, type:uint):void {
               movie.mission_mate(PLACE,9000);
            });
         }
         catch(error:Error)
         {
            failures.push(String(error) + " " + error.getStackTrace());
         }
         trace("ARROWS SHOT");
         trace("ARROWS RESULT " + (failures.length || cases == 0 ? "fail: " + failures.join("; ") : "pass"));
      }
   }
}
