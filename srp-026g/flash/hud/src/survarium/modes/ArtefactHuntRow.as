package survarium.modes
{
   import flash.display.Graphics;
   import flash.display.Shape;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import survarium.controls.ResearchUnits;
   import survarium.controls.TopRow;
   import survarium.data.LocalizationData;

   // Artifact Hunt (mode 13): the artefact at a glance, under the teams' bars where Research has its
   // units, in their look (ArtefactHuntLook). One circle, the orb in it:
   // - none in the world (the wait for it): grey, the orb dim;
   // - lying: grey, the orb bright, a ring as far round as its life left, the time under it;
   // - carried: in the carrier's team's colour (who carries is the minimaps' alone); the game's own
   //   player's (or the watched one's) larger, "You carry the artifact" under it.
   // Under that, while sudden death is on or comes with the next round, "Sudden death"; then the
   // round's own countdowns (0.46c2's "Round restarts in" and its pre-round text): the 3 s after a
   // delivery that a new round follows, and the round's 5 s at the spawns. Beside the match time
   // above them, the next respawn wave (ArtefactHuntWave). Drawn from the last
   // update (draw) and the time since it came (tick, every frame): nothing kept of earlier ones.
   public class ArtefactHuntRow extends TopRow
   {
      protected static const RADIUS:Number = ArtefactHuntLook.RADIUS;

      protected static const RING:Number = ArtefactHuntLook.RING;

      // The game's own carry: larger, as Research's unit the player is inside.
      public static const OWN_CARRY:Number = ResearchUnits.INSIDE;

      // From the bottom of the bars to the circle's centre (HUD.placeTopRow), room for OWN_CARRY.
      public static const TOP:Number = Math.ceil((RADIUS + RING) * OWN_CARRY) + 4;

      protected static const GAP:Number = 2;

      protected var _pip:Shape = new Shape();

      protected var _caption:TextField;

      protected var _sudden:TextField;

      protected var _banner:TextField;

      // The texts under the circle, top to bottom.
      protected var _lines:Array;

      protected var _state:ArtefactHuntState;

      // What the circle was last drawn with and its scale, the caption's colour last given (NaN none
      // yet): each is written again only when it changes, as a write makes the renderer tessellate
      // the shape or lay the text out anew (#3629). Only this row writes them.
      protected var _pipFill:uint;

      protected var _pipAlpha:Number;

      protected var _pipPart:Number = NaN;

      protected var _pipBright:Boolean;

      protected var _pipScale:Number = NaN;

      protected var _captionColour:Number = NaN;

      public var wave:ArtefactHuntWave;

      // The match time's label now (the indicator's frames may make it anew).
      protected var _clock:Function;

      // `captionFont`, `bannerFont`: labels of the movie whose embedded fonts the texts take
      // (Research's timers' and the pre-match countdown's); `clock`: the match time's label.
      public function ArtefactHuntRow(captionFont:TextField, bannerFont:TextField, clock:Function)
      {
         super();
         this._clock = clock;
         this.wave = new ArtefactHuntWave(captionFont);
         addChild(this.wave);
         addChild(this._pip);
         this._caption = ArtefactHuntLook.text(captionFont,16);
         this._sudden = ArtefactHuntLook.text(captionFont,16,ArtefactHuntLook.SUDDEN);
         this._banner = ArtefactHuntLook.text(bannerFont,18);
         addChild(this._sudden);
         addChild(this._caption);
         addChild(this._banner);
         this._lines = [this._sudden,this._caption,this._banner];
         visible = false;
      }

      public function draw(state:ArtefactHuntState, now:int) : void
      {
         this._state = state;
         this.tick(now);
      }

      public function clear() : void
      {
         this._state = null;
         visible = false;
      }

      // Every HUD frame: each write only when it changes what shows (#3629).
      public function tick(now:int) : void
      {
         var s:ArtefactHuntState = this._state;
         var shown:Boolean = s != null && s.phase != ArtefactHuntState.BEFORE_START;
         if(visible != shown)
         {
            visible = shown;
         }
         if(!shown)
         {
            return;
         }
         // the match time's box is measured for a wave that shows only
         this.wave.draw(s,now,s.waveLeftAt(now) > 0 ? this.clockBox() : null);
         this.drawPip(s,now);
         var y:Number = (RADIUS + RING) * this._pip.scaleY + GAP;
         y = this.line(this._sudden,s.sudden != ArtefactHuntState.SUDDEN_OFF ?
            LocalizationData.getName("st_srp_hud_artefact_hunt_sudden_death") : "",y);
         var caption:String = this.caption(s,now);
         var colour:uint = this.captionColour(s);
         // textColor colours the text there is: again when the text or the colour changes
         var recolour:Boolean = this._caption.text != caption || colour != this._captionColour;
         y = this.line(this._caption,caption,y);
         if(recolour)
         {
            this._caption.textColor = colour;
            this._captionColour = colour;
         }
         this.line(this._banner,this.banner(s,now),y + 2);
      }

      // The match time's text in the row's units, from its left to its right and from its top to its
      // digits' baseline; null while it is not shown.
      protected function clockBox() : Rectangle
      {
         var clock:* = this._clock();
         if(clock == null || clock.stage == null || !clock.visible || parent == null || clock.textField == null
            || clock.textField.text.length == 0)
         {
            return null;
         }
         var field:TextField = clock.textField;
         var box:Rectangle = field.getBounds(this);
         var k:Number = box.width / field.width;
         var wide:Number = (field.textWidth + 4) * k;
         var align:String = field.getTextFormat().align;
         var x:Number = align == "left" ? box.x : (align == "right" ? box.right - wide : box.x + (box.width - wide) / 2);
         return new Rectangle(x,box.y,wide,(2 + field.getLineMetrics(0).ascent) * k);
      }

      protected function drawPip(s:ArtefactHuntState, now:int) : void
      {
         var held:Boolean = s.artefact == ArtefactHuntState.HELD;
         var scale:Number = s.viewerCarries ? OWN_CARRY : 1;
         if(scale != this._pipScale)
         {
            this._pip.scaleX = this._pip.scaleY = scale;
            this._pipScale = scale;
         }
         var fill:uint = held ? ArtefactHuntLook.teamColour(s.carrierTeam,s) : ArtefactHuntLook.NOBODY;
         var alpha:Number = s.artefact == ArtefactHuntState.NOWHERE ? 0.5 : 0.9;
         var part:Number = s.artefact == ArtefactHuntState.LYING && s.phaseWhole > 0 ? s.phaseLeftAt(now) / s.phaseWhole : 0;
         var bright:Boolean = s.artefact != ArtefactHuntState.NOWHERE;
         if(fill == this._pipFill && alpha == this._pipAlpha && part == this._pipPart && bright == this._pipBright)
         {
            return;
         }
         var g:Graphics = this._pip.graphics;
         g.clear();
         ArtefactHuntLook.drawPip(g,fill,alpha,part);
         ArtefactHuntLook.drawOrb(g,RADIUS * 0.62,bright);
         this._pipFill = fill;
         this._pipAlpha = alpha;
         this._pipPart = part;
         this._pipBright = bright;
      }

      protected function caption(s:ArtefactHuntState, now:int) : String
      {
         if(s.viewerCarries)
         {
            return LocalizationData.getName("st_srp_hud_artefact_hunt_carrying");
         }
         if(s.artefact == ArtefactHuntState.LYING && s.phaseWhole > 0)
         {
            return ResearchUnits.timeText(s.phaseLeftAt(now));
         }
         return "";
      }

      protected function captionColour(s:ArtefactHuntState) : uint
      {
         return s.viewerCarries ? ArtefactHuntLook.GLOW : 0xFFFFFF;
      }

      // 0.46c2's round texts: "Round restarts in" with the 3 s left when a round follows, the
      // pre-match text with the round's 5 s at the spawns.
      protected function banner(s:ArtefactHuntState, now:int) : String
      {
         if(s.restarting)
         {
            return LocalizationData.getName("st_round_restart_in") + " " + ArtefactHuntLook.clock(s.phaseLeftAt(now));
         }
         if(s.frozen)
         {
            return LocalizationData.getName("st_final_countdown") + " " + ArtefactHuntLook.clock(s.phaseLeftAt(now));
         }
         return "";
      }

      // A text under the last, centred; "" hides it. The y under it. Whole pixels, read back as
      // written: each written only when it changes.
      protected function line(field:TextField, text:String, y:Number) : Number
      {
         if(field.visible != text.length > 0)
         {
            field.visible = text.length > 0;
         }
         if(field.text != text)
         {
            field.text = text;
         }
         if(!field.visible)
         {
            return y;
         }
         var x:Number = Math.round(-field.width / 2);
         if(field.x != x)
         {
            field.x = x;
         }
         if(field.y != Math.round(y))
         {
            field.y = Math.round(y);
         }
         return field.y + field.height;
      }

      override public function get contentBottom() : Number
      {
         var bottom:Number = (RADIUS + RING) * this._pip.scaleY;
         for each(var field:TextField in this._lines)
         {
            if(field.visible)
            {
               bottom = Math.max(bottom,field.y + field.height);
            }
         }
         return bottom;
      }

      // The texts shown now, for checks.
      public function get texts() : Object
      {
         return {wave:this.wave.visible ? this.wave.text : "",sudden:this._sudden.visible ? this._sudden.text : "",caption:this._caption.visible ? this._caption.text : "",
            banner:this._banner.visible ? this._banner.text : ""};
      }

      public function get carryScale() : Number
      {
         return this._pip.scaleY;
      }
   }
}
