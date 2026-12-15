package survarium.messages
{
   import flash.display.BitmapData;
   import flash.display.Graphics;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.filters.DropShadowFilter;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import flash.text.TextFormatAlign;
   import survarium.controls.Message;
   
   public class MessageNoClose extends SimpleMessage
   {
      
      protected var _text:String = "Hello I am test";
      
      protected var _patternSprite:Sprite = new Sprite();
      
      protected var _patternOverSprite:Sprite = new Sprite();
      
      protected var _pattern:BitmapData = new ContextPattern();
      
      protected const textOffset:uint = 32;
      
      public var _message:TextField = new TextField();
      
      public var _body:MovieClip = new McMeesageBackground_01();
      
      public function MessageNoClose()
      {
         super();
         addChild(this._body);
         addChild(this._patternSprite);
         addChild(this._patternOverSprite);
         this._message.x = this.textOffset;
         this._message.y = this.textOffset;
         this._message.width = this._body.width - this.textOffset * 2;
         addChild(this._message);
         this._body.addEventListener(MouseEvent.MOUSE_DOWN,this._startDrag);
         addEventListener(MouseEvent.MOUSE_UP,this._endDrag);
         var _loc1_:TextFormat = new TextFormat("Calibri",18,12372939,true);
         _loc1_.align = TextFormatAlign.CENTER;
         var _loc2_:Array = [new DropShadowFilter(2,90,0,1,3,3)];
         this._message.filters = _loc2_;
         this._message.defaultTextFormat = _loc1_;
         this._message.wordWrap = true;
         this._message.multiline = true;
         this._message.autoSize = TextFieldAutoSize.LEFT;
         this._message.selectable = false;
         this._message.mouseEnabled = false;
         this.text = this._text;
      }
      
      public function set text(param1:String) : void
      {
         this._text = param1;
         this._message.text = this._text;
         this.resize();
      }
      
      public function get text() : String
      {
         return this._text;
      }
      
      public function close(param1:Event = null) : void
      {
         this._body.removeEventListener(MouseEvent.MOUSE_DOWN,this._startDrag);
         removeEventListener(MouseEvent.MOUSE_UP,this._endDrag);
         if(parent)
         {
            parent.removeChild(this);
         }
         if(_closeCallback is Function)
         {
            _closeCallback(_id);
         }
         Message.close(_id);
      }
      
      private function _startDrag(param1:MouseEvent) : void
      {
         if(parent)
         {
            parent.addChild(this);
         }
         startDrag();
      }
      
      private function _endDrag(param1:MouseEvent) : void
      {
         stopDrag();
      }
      
      protected function resize() : void
      {
         if(this._message.height > 400)
         {
            this._message.autoSize = TextFieldAutoSize.NONE;
            this._message.height = 400;
         }
         else
         {
            this._message.autoSize = TextFieldAutoSize.LEFT;
         }
         this._body.height = Math.max(this._message.height + 40,80);
         this.updatePattern();
      }
      
      protected function updatePattern() : void
      {
         var _loc2_:Graphics = null;
         var _loc3_:int = 0;
         var _loc4_:int = 0;
         var _loc1_:uint = 8;
         if(Boolean(this._pattern) && Boolean(this._patternSprite))
         {
            this._patternSprite.alpha = 0.2;
            this._patternSprite.x = this._body.x + _loc1_ - 1;
            this._patternSprite.y = this._body.y + _loc1_;
            this._patternOverSprite.x = this._patternSprite.x;
            this._patternOverSprite.y = this._patternSprite.y;
            _loc2_ = this._patternSprite.graphics;
            _loc2_.clear();
            _loc3_ = this._body.width - _loc1_ * 2;
            _loc4_ = this._body.height - _loc1_ * 2;
            _loc2_.beginBitmapFill(this._pattern,null,true,true);
            _loc2_.drawRect(0,0,_loc3_,_loc4_);
            _loc2_.endFill();
            _loc2_ = this._patternOverSprite.graphics;
            _loc2_.clear();
            _loc2_.beginFill(0,0.7);
            _loc2_.drawRect(0,0,_loc3_,_loc4_);
            _loc2_.endFill();
         }
      }
   }
}

