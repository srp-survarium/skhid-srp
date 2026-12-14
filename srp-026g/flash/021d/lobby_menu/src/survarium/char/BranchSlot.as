package survarium.char
{
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Label;
   
   public class BranchSlot extends Label
   {
      
      public static const LOCK:uint = 0;
      
      public static const AVAILABLE:uint = 1;
      
      public static const OPEN:uint = 2;
      
      public static const UNLOCK:uint = 3;
      
      protected var _index:uint = 0;
      
      protected var _selectable:Boolean = true;
      
      protected var _mode:uint = 4294967295;
      
      protected var _data:Object;
      
      public function BranchSlot()
      {
         super();
      }
      
      public function get selectable() : Boolean
      {
         return this._selectable;
      }
      
      public function set selectable(param1:Boolean) : void
      {
         this._selectable = param1;
      }
      
      public function get index() : uint
      {
         return this._index;
      }
      
      public function set index(param1:uint) : void
      {
         this._index = param1;
      }
      
      public function get unlocked() : Boolean
      {
         return this._mode == OPEN;
      }
      
      public function get data() : Object
      {
         return this._data;
      }
      
      public function set data(param1:Object) : void
      {
         if(this._data == param1)
         {
            return;
         }
         this._data = param1;
         invalidate(InvalidationType.DATA);
      }
      
      public function setMode(param1:uint) : void
      {
         this._mode = param1;
         enabled = param1 != LOCK;
         if(param1 == LOCK)
         {
            setState("disabled");
         }
         else if(param1 == AVAILABLE)
         {
            setState("overuse");
         }
         else if(param1 == OPEN)
         {
            setState("down");
         }
         else if(param1 == UNLOCK)
         {
            setState("up");
         }
      }
      
      override public function toString() : String
      {
         return "[BranchSlot " + name + "]";
      }
      
      protected function updateSlot() : void
      {
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         mouseChildren = false;
         mouseEnabled = true;
      }
      
      override protected function draw() : void
      {
         super.draw();
         if(isInvalid(InvalidationType.DATA) || isInvalid(InvalidationType.STATE))
         {
            this.updateSlot();
         }
      }
   }
}

