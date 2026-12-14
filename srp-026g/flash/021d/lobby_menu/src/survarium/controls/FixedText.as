package survarium.controls
{
   import flash.display.Sprite;
   import flash.events.TimerEvent;
   import flash.text.TextField;
   import flash.utils.Timer;
   import scaleform.clik.constants.ConstrainMode;
   import scaleform.clik.motion.Tween;
   import scaleform.clik.utils.Constraints;
   
   public class FixedText extends Sprite
   {
      
      public var constraints:Constraints;
      
      public var textField:TextField;
      
      protected var _times:int = 0;
      
      protected var _mask:Sprite = new Sprite();
      
      protected var _timer:Timer = new Timer(3000);
      
      protected var _pos:int = 0;
      
      protected var _side:Boolean = true;
      
      protected var _text:String = "";
      
      protected var _tween:Tween;
      
      protected var _sw:int;
      
      protected var _mw:int;
      
      public function FixedText()
      {
         super();
         this._text = this.textField.text;
         this.constraints = new Constraints(this,ConstrainMode.COUNTER_SCALE);
         this.constraints.addElement("textField",this.textField,Constraints.LEFT);
         this._mw = width / scaleX;
         this.textField.defaultTextFormat = this.textField.getTextFormat();
         this.textField.autoSize = "left";
         this._mask.graphics.clear();
         this._mask.graphics.beginFill(0);
         this._mask.graphics.drawRect(0,0,this._mw,height);
         this._mask.graphics.endFill();
         this._tween = new Tween(0,this);
         this._sw = width;
         this.constraints.update(width,height);
         addChild(this._mask);
         this.mask = this._mask;
         this._timer.addEventListener(TimerEvent.TIMER,this.onTimer);
      }
      
      public function get shift() : int
      {
         return this._pos;
      }
      
      public function set shift(param1:int) : void
      {
         this._pos = param1;
         this.textField.x = this.shift;
      }
      
      public function get text() : String
      {
         return this._text;
      }
      
      public function set text(param1:String) : void
      {
         if(this._text != param1)
         {
            this.textField.text = param1;
            if(this.textField.textWidth < this._sw)
            {
               this.mask = null;
               removeChild(this._mask);
               this._timer.stop();
               this._tween.reset();
               this._tween.paused = true;
               this.shift = 1;
            }
            else
            {
               this.mask = this._mask;
               addChild(this._mask);
               this._timer.reset();
               this._timer.start();
               this._tween.reset();
               this._tween.paused = true;
               this._side = true;
               this.shift = 1;
            }
            this._text = param1;
         }
      }
      
      protected function onTimer(param1:TimerEvent) : void
      {
         if(!this.textField)
         {
            return;
         }
         if(this._side)
         {
            this._tween.duration = 1000;
            this._tween.reset();
            this._tween.paused = false;
            this._tween.props = {"shift":this._mask.width - this.textField.width - 1};
         }
         else
         {
            this._tween.duration = 500;
            this._tween.reset();
            this._tween.paused = false;
            this._tween.props = {"shift":1};
         }
         this._side = !this._side;
      }
   }
}

