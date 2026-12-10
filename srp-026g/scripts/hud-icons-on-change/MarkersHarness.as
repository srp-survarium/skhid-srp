package
{
   import flash.display.*;
   import flash.events.*;
   import flash.geom.ColorTransform;
   import flash.net.URLRequest;
   import flash.system.*;

   // Exe patch 321 (docs/notes/hud-icons-on-change.md): a row whose only changes are its place
   // (x, y, z) and its alpha is set by the exe on HUDIconLayer.markersById[id] (x, y, scaleY,
   // scaleX = z x baseScale, alpha = a / 255), not sent to set_player_icons_props. Here two markers
   // of each kind get the same rows, one through set_player_icons_props (the movie's way) and one
   // through markersById as the exe sets it, and every display field must be the same after each
   // step: a teammate, an object, an enemy shown in a replay (red again at every row by the movie),
   // a marker that may not show (a live match's enemy), and a hidden one (off the screen).
   // "MARKERS RESULT pass" or "... fail: ...".
   public class MarkersHarness extends Sprite
   {
      private var icons:Loader = new Loader();
      private var failures:Array = [];
      private var done:Boolean = false;

      public function MarkersHarness()
      {
         icons.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,
            function(e:UncaughtErrorEvent):void { e.preventDefault(); failures.push(String(e.error)); });
         icons.load(new URLRequest("player_icons.swf"),new LoaderContext(false,new ApplicationDomain()));
         addEventListener(Event.ENTER_FRAME,tick);
      }

      private function check(ok:Boolean, message:String) : void
      {
         trace("MARKERS " + (ok ? "ok " : "FAIL ") + message);
         if(!ok) failures.push(message);
      }

      private static function cx(t:ColorTransform) : String
      {
         return [t.redMultiplier,t.greenMultiplier,t.blueMultiplier,t.alphaMultiplier,t.redOffset,t.greenOffset,t.blueOffset,t.alphaOffset].join(",");
      }

      // What a marker shows: its place, scale, alpha, visibility and every part's colour.
      private static function shown(m:*) : String
      {
         var parts:Array = [];
         for(var i:int = 0; m.icon != null && i < m.icon.numChildren; i++)
         {
            parts.push(cx(m.icon.getChildAt(i).transform.colorTransform));
         }
         var matrix:* = m.transform.matrix;
         return [m.x,m.y,m.scaleX,m.scaleY,m.alpha,m.visible,matrix.a,matrix.b,matrix.c,matrix.d,matrix.tx,matrix.ty,
                 m.textField ? m.textField.textColor + "/" + m.textField.visible : "-",parts.join(";")].join(" ");
      }

      // The exe's way for one row: only `place` ({x, y, z}) and `a` of it, as icons_on_change.rs sets them.
      private static function direct(markers:Array, id:uint, row:Object) : void
      {
         var m:* = markers[id];
         if(m == null) return;
         if(row.x != undefined)
         {
            var scale:Number = row.z * m.baseScale;
            m.x = row.x;
            m.y = row.y;
            m.scaleY = scale;
            m.scaleX = scale;
         }
         if(row.a != undefined)
         {
            m.alpha = row.a / 255;
         }
      }

      private function tick(e:Event) : void
      {
         if(done) return;
         try
         {
            var root_:* = icons.content;
            if(root_ == null || root_.iconControl == null) return;
            done = true;
            addChild(icons);
            var layer:* = root_.iconControl;
            var markers:Array = layer.markersById;
            check(markers != null,"the layer has markersById");
            // pairs: [the movie's id, the exe's id, kind, baseScale]; 0..3 players, 40..43 objects
            var pairs:Array = [[0,1,0,1],[40,41,1,0.5],[2,3,0,1],[4,5,0,1],[42,43,1,0.7]];
            for each(var pair:Array in pairs)
            {
               root_.create_player_icon(pair[0],pair[2],pair[3]);
               root_.create_player_icon(pair[1],pair[2],pair[3]);
               if(pair[2] == 0)
               {
                  root_.set_player_icon_name(pair[0],"name");
                  root_.set_player_icon_name(pair[1],"name");
               }
               check(markers[pair[0]] != null && markers[pair[0]] != markers[pair[1]],"marker " + pair[0] + " by id");
            }
            // 2, 3 enemies shown (a replay); 4, 5 enemies of a live match (never shown)
            root_.set_enemy_icon_ids([2,3,4,5]);
            var steps:Array = [
               // the first rows, the movie's way for both (visible, colour, name)
               [{visible:true,x:100.25,y:50.5,z:0.8125,a:240,rgb:0xFFFFFF,name_visible:true},false],
               // a frame's moves
               [{x:101.75,y:49.125,z:0.8,a:238},true],
               [{x:102.5,y:48.0,z:0.78125},true],
               [{a:200},true],
               [{x:-3.5,y:700.25,z:1.5,a:255},true],
               // off the screen, then a move while hidden, back on
               [{visible:false},false],
               [{x:10,y:20,z:0.5},true],
               [{visible:true,x:11,y:21,z:0.5},false],
               [{x:12.125,y:22.375,z:0.4375,a:17},true]];
            for(var replay:int = 0; replay < 2; replay++)
            {
               root_.srp_show_enemies(replay == 1);
               for(var s:int = 0; s < steps.length; s++)
               {
                  var props:Array = [];
                  for each(pair in pairs)
                  {
                     var row:Object = steps[s][0];
                     var movie:Object = {id:pair[0]};
                     var exe:Object = {id:pair[1]};
                     for(var key:String in row)
                     {
                        movie[key] = row[key];
                        exe[key] = row[key];
                     }
                     props.push(movie);
                     if(steps[s][1]) direct(markers,pair[1],exe); else props.push(exe);
                  }
                  root_.set_player_icons_props(props);
                  for each(pair in pairs)
                  {
                     // a hidden marker draws nothing: hidden alike is the same picture (a marker
                     // that may not show keeps the place the exe last set on it, unseen)
                     var hidden:Boolean = !markers[pair[0]].visible && !markers[pair[1]].visible;
                     var a:String = hidden ? "hidden" : shown(markers[pair[0]]);
                     var b:String = hidden ? "hidden" : shown(markers[pair[1]]);
                     check(a == b,(replay ? "replay" : "live") + " step " + s + " id " + pair[0] + ": " + (a == b ? a : a + " | " + b));
                  }
               }
            }
            trace("MARKERS RESULT " + (failures.length ? "fail: " + failures.join("; ") : "pass"));
         }
         catch(error:Error)
         {
            trace("MARKERS RESULT fail: " + error + " " + error.getStackTrace());
            done = true;
         }
      }
   }
}
